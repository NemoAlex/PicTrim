use super::batch::{process_item, run_batch, send_directory_source, send_file_source, ItemResult};
use super::image::{
    buffer_suffix_with_options, effective_output_format, ensure_vips, mime_for_output_format,
    resize_image,
};
use super::pdf_images::process_pdf;
use super::preview::{load_preview_directory_blocking, render_preview_blocking};
use super::settings::{migrate_settings_value, validate_settings, write_atomic};
use super::source::{
    file_rel, file_uri_to_path, is_hidden_name, is_pdf, is_supported_image, is_temp_output_name,
    output_inside_input, output_path, temp_output_path, TEMP_COUNTER,
};
use super::{WorkItem, WorkKind};
use crate::model::{
    BatchPhase, BatchSettings, CropHorizontal, CropVertical, OutputFormat, ResizeMode, Rotation,
    MAX_CONCURRENCY,
};
use crate::pdf;
use rs_vips::VipsImage;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use rs_vips::Vips;

static VIPS_TEST_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

#[test]
fn recognizes_supported_images_case_insensitively() {
    assert!(is_supported_image(Path::new("a.JPG")));
    assert!(is_supported_image(Path::new("a.webp")));
    assert!(!is_supported_image(Path::new("a.txt")));
    assert!(is_pdf(Path::new("a.PDF")));
}

#[test]
fn maps_output_extension() {
    let output = output_path(Path::new("/out"), Path::new("a/b.png"), OutputFormat::Webp);
    assert_eq!(output, PathBuf::from("/out/a/b.webp"));
}

#[test]
fn keeps_output_extension_when_requested() {
    let output = output_path(Path::new("/out"), Path::new("a/b.png"), OutputFormat::Keep);
    assert_eq!(output, PathBuf::from("/out/a/b.png"));
}

#[test]
fn rejects_output_inside_input_but_allows_others() {
    let base = std::env::temp_dir().join(format!(
        "pictrim-io-{}-{}",
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let input = base.join("input");
    let nested = input.join("out");
    let sibling = base.join("output");
    fs::create_dir_all(&input).unwrap();

    assert!(output_inside_input(&input, &nested));
    assert!(!output_inside_input(&input, &sibling));
    assert!(!output_inside_input(&input, &input));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn temp_output_path_keeps_extension_for_vips_format_detection() {
    let temp = temp_output_path(Path::new("/out/a/photo.jpg"));
    assert_eq!(temp.extension().and_then(OsStr::to_str), Some("jpg"));
    assert!(temp
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap()
        .contains(".pictrim-tmp-"));
}

#[test]
fn hidden_names_start_with_dot() {
    assert!(is_hidden_name(OsStr::new(".git")));
    assert!(!is_hidden_name(OsStr::new("photos")));
}

#[test]
fn recognizes_pictrim_temp_outputs() {
    assert!(is_temp_output_name(OsStr::new(
        "photo.pictrim-tmp-123-0.jpg"
    )));
    assert!(!is_temp_output_name(OsStr::new("photo.jpg")));
}

#[test]
fn single_directory_source_keeps_legacy_relative_paths() {
    let base = temp_test_dir("single-source");
    let input = base.join("photos");
    let output = base.join("out");
    fs::create_dir_all(input.join("nested")).unwrap();
    fs::write(input.join("nested").join("a.jpg"), b"not-real").unwrap();

    let settings = test_settings(vec![input.to_string_lossy().to_string()], &output);
    let mut items = Vec::new();
    let mut enqueue = |item| {
        items.push(item);
        true
    };
    assert!(send_directory_source(
        &mut enqueue,
        &input,
        None,
        &output,
        &settings,
        &AtomicBool::new(false)
    )
    .unwrap());

    let item = items.pop().unwrap();
    assert_eq!(item.rel, PathBuf::from("nested/a.jpg"));
    assert_eq!(item.dst, output.join("nested/a.jpg"));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn mixed_sources_wrap_directories_and_keep_files_at_root() {
    let base = temp_test_dir("mixed-source");
    let input = base.join("photos");
    let output = base.join("out");
    let loose = base.join("loose.jpg");
    fs::create_dir_all(&input).unwrap();
    fs::write(input.join("a.jpg"), b"not-real").unwrap();
    fs::write(&loose, b"not-real").unwrap();

    let settings = test_settings(
        vec![
            input.to_string_lossy().to_string(),
            loose.to_string_lossy().to_string(),
        ],
        &output,
    );
    let mut items = Vec::new();
    let mut enqueue = |item| {
        items.push(item);
        true
    };
    assert!(send_directory_source(
        &mut enqueue,
        &input,
        Some(Path::new("photos")),
        &output,
        &settings,
        &AtomicBool::new(false)
    )
    .unwrap());
    assert!(send_file_source(
        &mut enqueue,
        &loose,
        file_rel(&loose),
        &output,
        &settings
    ));

    let mut rels: Vec<PathBuf> = items.into_iter().map(|item| item.rel).collect();
    rels.sort();
    assert_eq!(
        rels,
        vec![PathBuf::from("loose.jpg"), PathBuf::from("photos/a.jpg")]
    );

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn preview_tree_uses_batch_relative_paths() {
    let base = temp_test_dir("preview-paths");
    let input = base.join("photos");
    let output = base.join("out");
    fs::create_dir_all(input.join("nested")).unwrap();
    fs::write(input.join("nested").join("a.jpg"), b"not-real").unwrap();

    let settings = test_settings(vec![input.to_string_lossy().to_string()], &output);
    let nested = Some(input.join("nested").to_string_lossy().into_owned());
    let items = load_preview_directory_blocking(settings, nested.clone(), 0, 10)
        .unwrap()
        .entries;
    assert_eq!(Path::new(&items[0].rel), PathBuf::from("nested/a.jpg"));

    let loose = base.join("loose.png");
    fs::write(&loose, b"not-real").unwrap();
    let settings = test_settings(
        vec![
            input.to_string_lossy().to_string(),
            loose.to_string_lossy().to_string(),
        ],
        &output,
    );
    let root = load_preview_directory_blocking(settings.clone(), None, 0, 10).unwrap();
    let children = load_preview_directory_blocking(settings, nested, 0, 10).unwrap();
    let rels: Vec<PathBuf> = root
        .entries
        .into_iter()
        .chain(children.entries)
        .filter(|e| e.kind == "file")
        .map(|e| PathBuf::from(e.rel))
        .collect();
    assert_eq!(
        rels,
        vec![
            PathBuf::from("loose.png"),
            PathBuf::from("photos/nested/a.jpg")
        ]
    );

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn preview_tree_filters_hidden_temp_and_non_images() {
    let base = temp_test_dir("preview-filters");
    let input = base.join("photos");
    let output = base.join("out");
    fs::create_dir_all(input.join(".hidden")).unwrap();
    fs::write(input.join("a.jpg"), b"not-real").unwrap();
    fs::write(input.join("notes.txt"), b"not-real").unwrap();
    fs::write(input.join("a.pictrim-tmp-123-0.jpg"), b"not-real").unwrap();
    fs::write(input.join(".hidden").join("b.jpg"), b"not-real").unwrap();

    let settings = test_settings(vec![input.to_string_lossy().to_string()], &output);
    let rels: Vec<PathBuf> = load_preview_directory_blocking(settings, None, 0, 10)
        .unwrap()
        .entries
        .into_iter()
        .map(|item| PathBuf::from(item.rel))
        .collect();
    assert_eq!(rels, vec![PathBuf::from("a.jpg")]);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn preview_directory_pages_one_level_without_recursive_scan() {
    let base = temp_test_dir("preview-directory-page");
    let input = base.join("photos");
    let output = base.join("out");
    fs::create_dir_all(input.join("nested")).unwrap();
    fs::write(input.join("a.jpg"), b"not-real").unwrap();
    fs::write(input.join("nested").join("b.jpg"), b"not-real").unwrap();

    let settings = test_settings(vec![input.to_string_lossy().to_string()], &output);
    let first = load_preview_directory_blocking(settings.clone(), None, 0, 1).unwrap();
    assert_eq!(first.entries.len(), 1);
    assert!(first.next_offset.is_some());
    assert!(first
        .entries
        .iter()
        .all(|entry| entry.rel == "a.jpg" || entry.rel == "nested"));

    let full = load_preview_directory_blocking(settings, None, 0, 10).unwrap();
    let rels: Vec<String> = full.entries.into_iter().map(|entry| entry.rel).collect();
    assert!(rels.contains(&"a.jpg".to_string()));
    assert!(rels.contains(&"nested".to_string()));
    assert!(!rels.contains(&"nested/b.jpg".to_string()));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn migrates_legacy_input_dir_setting() {
    let value = serde_json::json!({
        "inputDir": "/tmp/photos",
        "outputDir": "/tmp/out",
        "maxSide": 2000,
        "quality": 85,
        "concurrency": 4,
        "outputFormat": "keep",
        "copyNonImages": false,
        "skipExisting": true
    });

    let migrated = migrate_settings_value(value);
    let settings: BatchSettings = serde_json::from_value(migrated).unwrap();
    assert_eq!(settings.input_sources, vec!["/tmp/photos"]);
    assert_eq!(settings.resize_mode, ResizeMode::FitLongestSide);
    assert_eq!(settings.rotation, Rotation::Auto);
}

#[test]
fn decodes_file_uris_with_spaces_and_unicode() {
    assert_eq!(
        file_uri_to_path("file://localhost.invalid/share/a.jpg"),
        None
    );
    assert_eq!(
        file_uri_to_path("file:///Users/nemo/My%20Photos/%E5%9B%BE%E7%89%87.jpg").as_deref(),
        Some("/Users/nemo/My Photos/图片.jpg")
    );
    assert_eq!(
        file_uri_to_path("file://localhost/tmp/a.png").as_deref(),
        Some("/tmp/a.png")
    );
}

#[test]
fn resize_can_replace_source_file_through_temp_output() {
    let _guard = VIPS_TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap();
    Vips::init("PicTrimTest").expect("initialize libvips");
    Vips::concurrency_set(1);

    let dir = std::env::temp_dir().join(format!(
        "pictrim-test-{}-{}",
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&dir).unwrap();
    let image_path = dir.join("source.png");
    fs::write(&image_path, ONE_BY_ONE_PNG).unwrap();

    let settings = BatchSettings {
        input_sources: vec![dir.to_string_lossy().to_string()],
        output_dir: dir.to_string_lossy().to_string(),
        resize_mode: ResizeMode::FitLongestSide,
        max_side: 1,
        width: 1,
        height: 1,
        allow_upscale: false,
        crop_horizontal: CropHorizontal::Center,
        crop_vertical: CropVertical::Center,
        rotation: Rotation::Auto,
        quality: 85,
        concurrency: 1,
        output_format: OutputFormat::Keep,
        copy_non_images: false,
        skip_existing: false,
    };

    let result = resize_image(&image_path, &image_path, &settings);
    let _ = fs::remove_dir_all(&dir);
    assert!(result.is_ok(), "{result:?}");
}

#[test]
fn render_preview_does_not_create_output_file() {
    let _guard = VIPS_TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap();
    let _ = ensure_vips();

    let dir = temp_test_dir("render-preview");
    let input = dir.join("input");
    let output = dir.join("out");
    fs::create_dir_all(&input).unwrap();
    let image_path = input.join("source.png");
    fs::write(&image_path, ONE_BY_ONE_PNG).unwrap();

    let settings = test_settings(vec![input.to_string_lossy().to_string()], &output);
    let result =
        render_preview_blocking(settings, image_path.to_string_lossy().to_string()).unwrap();

    assert_eq!(result.before.width, 1);
    assert_eq!(result.before.height, 1);
    assert_eq!(result.after.width, 1);
    assert_eq!(result.after.height, 1);
    assert!(!output.exists());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn preview_output_format_matches_effective_output() {
    for name in ["test.gif", "test.bmp", "test.tiff"] {
        let format = effective_output_format(Path::new(name), OutputFormat::Keep);
        assert_eq!(format, OutputFormat::Keep);
        assert_eq!(mime_for_output_format(format), "image/png");
        assert_eq!(
            super::image::save_path_with_options(Path::new(name), format, 80),
            name
        );
    }
    assert_eq!(
        buffer_suffix_with_options(OutputFormat::Jpg, 82),
        ".jpg[Q=82,strip,interlace]"
    );
    assert_eq!(
        buffer_suffix_with_options(OutputFormat::Png, 82),
        ".png[compression=6,strip]"
    );
    assert_eq!(
        buffer_suffix_with_options(OutputFormat::Webp, 82),
        ".webp[Q=82,strip]"
    );
    assert_eq!(
        mime_for_output_format(effective_output_format(
            Path::new("source.png"),
            OutputFormat::Keep
        )),
        "image/png"
    );
}

#[test]
fn qpdf_binding_enumerates_unique_page_image() {
    let dir = temp_test_dir("pdf-enumerate");
    fs::create_dir_all(&dir).unwrap();
    let src = dir.join("source.pdf");
    write_test_pdf(&src, "/FlateDecode", true);

    let mut document = pdf::Document::open(&src).unwrap();
    let images = document.images().unwrap();
    assert_eq!(images.len(), 1, "the same object is referenced twice");
    assert_eq!(images[0].first_page, 1);
    assert_eq!((images[0].width, images[0].height), (2, 2));
    assert_eq!(images[0].filter, pdf::FILTER_FLATE);
    assert!(!document.is_encrypted());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn pdf_keep_rewrites_images_and_preserves_container() {
    let _guard = VIPS_TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap();
    let _ = ensure_vips();
    let dir = temp_test_dir("pdf-keep");
    let output = dir.join("out");
    fs::create_dir_all(&output).unwrap();
    let src = dir.join("source.pdf");
    let dst = output.join("source.pdf");
    write_test_pdf(&src, "/FlateDecode", false);
    let settings = test_settings(vec![src.to_string_lossy().to_string()], &output);

    let result = process_pdf(&src, &dst, &settings, &AtomicBool::new(false)).unwrap();
    assert_eq!(result.embedded_images, 1);
    assert!(dst.is_file());
    pdf::check(&dst).unwrap();
    let mut output_document = pdf::Document::open(&dst).unwrap();
    let images = output_document.images().unwrap();
    assert_eq!(images.len(), 1);
    assert_eq!(images[0].filter, pdf::FILTER_DCT);
    let old_stream = [
        120, 156, 251, 207, 192, 192, 240, 31, 132, 255, 255, 103, 0, 0, 28, 239, 4, 252,
    ];
    assert!(!fs::read(&dst)
        .unwrap()
        .windows(old_stream.len())
        .any(|window| window == old_stream));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn pdf_extract_uses_page_and_image_names() {
    let _guard = VIPS_TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap();
    let _ = ensure_vips();
    let dir = temp_test_dir("pdf-extract");
    let output = dir.join("out");
    fs::create_dir_all(&output).unwrap();
    let src = dir.join("source.pdf");
    let dst = output.join("source");
    write_test_pdf(&src, "/FlateDecode", true);
    let mut settings = test_settings(vec![src.to_string_lossy().to_string()], &output);
    settings.output_format = OutputFormat::Png;

    let result = process_pdf(&src, &dst, &settings, &AtomicBool::new(false)).unwrap();
    assert_eq!(result.embedded_images, 1);
    assert!(dst.join("page-0001-image-0001.png").is_file());
    assert_eq!(fs::read_dir(&dst).unwrap().count(), 1);

    settings.skip_existing = false;
    process_pdf(&src, &dst, &settings, &AtomicBool::new(false)).unwrap();
    fs::write(dst.join("notes.txt"), b"keep").unwrap();
    assert!(process_pdf(&src, &dst, &settings, &AtomicBool::new(false)).is_err());
    assert_eq!(fs::read(dst.join("notes.txt")).unwrap(), b"keep");
    assert!(dst.join("page-0001-image-0001.png").is_file());

    let blocked = output.join("blocked.pdf");
    fs::create_dir(&blocked).unwrap();
    settings.output_format = OutputFormat::Keep;
    assert!(process_pdf(&src, &blocked, &settings, &AtomicBool::new(false)).is_err());
    assert!(blocked.is_dir());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn unsupported_pdf_image_leaves_no_formal_output() {
    let _guard = VIPS_TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap();
    let _ = ensure_vips();
    let dir = temp_test_dir("pdf-unsupported");
    let output = dir.join("out");
    fs::create_dir_all(&output).unwrap();
    let src = dir.join("source.pdf");
    let dst = output.join("source.pdf");
    write_test_pdf(&src, "/CCITTFaxDecode", false);
    let settings = test_settings(vec![src.to_string_lossy().to_string()], &output);

    let result = process_pdf(&src, &dst, &settings, &AtomicBool::new(false));
    assert!(result.is_err());
    assert!(!dst.exists());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fixed_pdf_fixtures_cover_traversal_security_and_common_images() {
    let _guard = VIPS_TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap();
    let _ = ensure_vips();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");

    for (name, expected) in [
        ("repeated-reference.pdf", 1),
        ("nested-form.pdf", 1),
        ("inline-image.pdf", 1),
        ("shared-smask.pdf", 2),
    ] {
        let mut document = pdf::Document::open(&fixtures.join(name)).unwrap();
        assert_eq!(document.images().unwrap().len(), expected, "{name}");
    }

    let signed = pdf::Document::open(&fixtures.join("signed-field.pdf")).unwrap();
    assert!(signed.has_signatures());
    let encrypted = pdf::Document::open(&fixtures.join("encrypted-empty-password.pdf")).unwrap();
    assert!(encrypted.is_encrypted());
    assert!(pdf::Document::open(&fixtures.join("encrypted-password-required.pdf")).is_err());

    let dir = temp_test_dir("pdf-common-fixtures");
    fs::create_dir_all(&dir).unwrap();
    let poppler_available = std::process::Command::new("pdftoppm")
        .arg("-h")
        .output()
        .is_ok();
    for name in [
        "rgb-jpeg.pdf",
        "flate-gray.pdf",
        "flate-rgb.pdf",
        "cmyk.pdf",
        "indexed.pdf",
        "icc-based.pdf",
        "smask.pdf",
        "shared-smask.pdf",
        "repeated-reference.pdf",
        "nested-form.pdf",
        "inline-image.pdf",
    ] {
        let src = fixtures.join(name);
        let dst = dir.join(name);
        let settings = test_settings(vec![src.to_string_lossy().to_string()], &dir);
        process_pdf(&src, &dst, &settings, &AtomicBool::new(false))
            .unwrap_or_else(|err| panic!("{name}: {err}"));
        pdf::check(&dst).unwrap_or_else(|err| panic!("{name}: {err}"));
        if poppler_available {
            let stem = name.trim_end_matches(".pdf");
            let before_prefix = dir.join(format!("{stem}-before"));
            let after_prefix = dir.join(format!("{stem}-after"));
            for (pdf_path, prefix) in [(&src, &before_prefix), (&dst, &after_prefix)] {
                assert!(std::process::Command::new("pdftoppm")
                    .env("XDG_CACHE_HOME", dir.join("font-cache"))
                    .args(["-png", "-r", "72", "-singlefile"])
                    .arg(pdf_path)
                    .arg(prefix)
                    .status()
                    .unwrap()
                    .success());
            }
            let before = VipsImage::new_from_file(before_prefix.with_extension("png")).unwrap();
            let after = VipsImage::new_from_file(after_prefix.with_extension("png")).unwrap();
            assert_eq!(
                (before.get_width(), before.get_height()),
                (after.get_width(), after.get_height()),
                "{name}"
            );
        }
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn poppler_preserves_page_geometry_and_text_positions_when_available() {
    if std::process::Command::new("pdftoppm")
        .arg("-h")
        .output()
        .is_err()
    {
        return;
    }
    let _guard = VIPS_TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap();
    let _ = ensure_vips();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let src = fixtures.join("flate-rgb.pdf");
    let dir = temp_test_dir("pdf-poppler");
    fs::create_dir_all(&dir).unwrap();
    let dst = dir.join("output.pdf");
    let settings = test_settings(vec![src.to_string_lossy().to_string()], &dir);
    process_pdf(&src, &dst, &settings, &AtomicBool::new(false)).unwrap();

    let before_bbox = dir.join("before.html");
    let after_bbox = dir.join("after.html");
    assert!(std::process::Command::new("pdftotext")
        .env("XDG_CACHE_HOME", dir.join("font-cache"))
        .args(["-bbox"])
        .arg(&src)
        .arg(&before_bbox)
        .status()
        .unwrap()
        .success());
    assert!(std::process::Command::new("pdftotext")
        .env("XDG_CACHE_HOME", dir.join("font-cache"))
        .args(["-bbox"])
        .arg(&dst)
        .arg(&after_bbox)
        .status()
        .unwrap()
        .success());
    assert_eq!(
        fs::read(&before_bbox).unwrap(),
        fs::read(&after_bbox).unwrap()
    );

    let before_info = std::process::Command::new("pdfinfo")
        .arg(&src)
        .output()
        .unwrap();
    let after_info = std::process::Command::new("pdfinfo")
        .arg(&dst)
        .output()
        .unwrap();
    assert!(before_info.status.success() && after_info.status.success());
    let geometry = |bytes: &[u8]| {
        String::from_utf8_lossy(bytes)
            .lines()
            .filter(|line| line.starts_with("Pages:") || line.starts_with("Page size:"))
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    assert_eq!(geometry(&before_info.stdout), geometry(&after_info.stdout));

    for (pdf_path, prefix) in [(&src, "before"), (&dst, "after")] {
        assert!(std::process::Command::new("pdftoppm")
            .env("XDG_CACHE_HOME", dir.join("font-cache"))
            .args(["-png", "-r", "72", "-singlefile"])
            .arg(pdf_path)
            .arg(dir.join(prefix))
            .status()
            .unwrap()
            .success());
    }
    let before = VipsImage::new_from_file(dir.join("before.png")).unwrap();
    let after = VipsImage::new_from_file(dir.join("after.png")).unwrap();
    assert_eq!(
        (before.get_width(), before.get_height()),
        (after.get_width(), after.get_height())
    );

    if let Ok(visual_dir) = std::env::var("PICTRIM_PDF_VISUAL_OUTPUT") {
        let visual_dir = PathBuf::from(visual_dir);
        fs::create_dir_all(&visual_dir).unwrap();
        fs::copy(&src, visual_dir.join("before.pdf")).unwrap();
        fs::copy(&dst, visual_dir.join("after.pdf")).unwrap();
        fs::copy(dir.join("before.png"), visual_dir.join("before.png")).unwrap();
        fs::copy(dir.join("after.png"), visual_dir.join("after.png")).unwrap();
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn pdf_failure_cancel_skip_and_overwrite_are_atomic() {
    let _guard = VIPS_TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap();
    let _ = ensure_vips();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let dir = temp_test_dir("pdf-atomic");
    fs::create_dir_all(&dir).unwrap();

    for name in ["unsupported-jbig2.pdf", "corrupt-stream.pdf"] {
        let src = fixtures.join(name);
        let dst = dir.join(format!("{name}.out.pdf"));
        fs::write(&dst, b"existing-output").unwrap();
        let settings = test_settings(vec![src.to_string_lossy().to_string()], &dir);
        assert!(process_pdf(&src, &dst, &settings, &AtomicBool::new(false)).is_err());
        assert_eq!(fs::read(&dst).unwrap(), b"existing-output");
    }

    let src = fixtures.join("flate-rgb.pdf");
    let dst = dir.join("cancelled.pdf");
    assert!(process_pdf(
        &src,
        &dst,
        &test_settings(vec![src.to_string_lossy().to_string()], &dir),
        &AtomicBool::new(true)
    )
    .is_err());
    assert!(!dst.exists());

    let existing_dir = dir.join("extract-existing");
    fs::create_dir_all(&existing_dir).unwrap();
    let item = WorkItem {
        src: src.clone(),
        rel: PathBuf::from("flate-rgb.pdf"),
        dst: existing_dir,
        kind: WorkKind::Pdf,
    };
    let mut settings = test_settings(vec![src.to_string_lossy().to_string()], &dir);
    settings.output_format = OutputFormat::Png;
    assert!(matches!(
        process_item(&item, &settings, &AtomicBool::new(false)),
        ItemResult::Skipped
    ));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn signed_and_empty_password_pdf_keep_expected_security_state() {
    let _guard = VIPS_TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap();
    let _ = ensure_vips();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let dir = temp_test_dir("pdf-security");
    fs::create_dir_all(&dir).unwrap();

    let signed_src = fixtures.join("signed-field.pdf");
    let signed_dst = dir.join("signed.pdf");
    let signed_result = process_pdf(
        &signed_src,
        &signed_dst,
        &test_settings(vec![signed_src.to_string_lossy().to_string()], &dir),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(signed_result.warnings.len(), 1);
    assert!(pdf::Document::open(&signed_dst).unwrap().has_signatures());

    let encrypted_src = fixtures.join("encrypted-empty-password.pdf");
    let encrypted_dst = dir.join("encrypted.pdf");
    process_pdf(
        &encrypted_src,
        &encrypted_dst,
        &test_settings(vec![encrypted_src.to_string_lossy().to_string()], &dir),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert!(pdf::Document::open(&encrypted_dst).unwrap().is_encrypted());

    let locked_src = fixtures.join("encrypted-password-required.pdf");
    let locked_dst = dir.join("locked.pdf");
    assert!(process_pdf(
        &locked_src,
        &locked_dst,
        &test_settings(vec![locked_src.to_string_lossy().to_string()], &dir),
        &AtomicBool::new(false),
    )
    .is_err());
    assert!(!locked_dst.exists());

    let _ = fs::remove_dir_all(&dir);
}

const ONE_BY_ONE_PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 4, 0,
    0, 0, 181, 28, 12, 2, 0, 0, 0, 11, 73, 68, 65, 84, 120, 218, 99, 252, 255, 31, 0, 3, 3, 2, 0,
    239, 191, 167, 219, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

fn temp_test_dir(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "pictrim-{label}-{}-{}",
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    ))
}

fn write_test_pdf(path: &Path, filter: &str, duplicate_draw: bool) {
    let image_data = [
        120, 156, 251, 207, 192, 192, 240, 31, 132, 255, 255, 103, 0, 0, 28, 239, 4, 252,
    ];
    let draws = if duplicate_draw {
        "q 40 0 0 40 20 20 cm /Im1 Do Q q 20 0 0 20 70 20 cm /Im1 Do Q"
    } else {
        "q 40 0 0 40 20 20 cm /Im1 Do Q"
    };
    let content = format!("BT /F1 12 Tf 20 90 Td (PicTrim PDF text) Tj ET {draws}");
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 140 120] /Resources << /XObject << /Im1 5 0 R >> /Font << /F1 6 0 R >> >> /Contents 4 0 R >>".to_vec(),
        stream_object(b"", content.as_bytes()),
        stream_object(
            format!("/Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter {filter}").as_bytes(),
            &image_data,
        ),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ];
    let mut pdf = b"%PDF-1.7\n%\xD0\xD4\xC5\xD8\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.drain(..).enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        pdf.extend_from_slice(&object);
        pdf.extend_from_slice(b"\nendobj\n");
    }
    let xref = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n", offsets.len() + 1).as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for offset in offsets {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!("trailer\n<< /Size 7 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    fs::write(path, pdf).unwrap();
}

fn stream_object(dict: &[u8], data: &[u8]) -> Vec<u8> {
    let mut result = format!(
        "<< {} /Length {} >>\nstream\n",
        String::from_utf8_lossy(dict),
        data.len()
    )
    .into_bytes();
    result.extend_from_slice(data);
    result.extend_from_slice(b"\nendstream");
    result
}

fn test_settings(input_sources: Vec<String>, output_dir: &Path) -> BatchSettings {
    BatchSettings {
        input_sources,
        output_dir: output_dir.to_string_lossy().to_string(),
        resize_mode: ResizeMode::FitLongestSide,
        max_side: 2000,
        width: 2000,
        height: 2000,
        allow_upscale: false,
        crop_horizontal: CropHorizontal::Center,
        crop_vertical: CropVertical::Center,
        rotation: Rotation::Auto,
        quality: 85,
        concurrency: 1,
        output_format: OutputFormat::Keep,
        copy_non_images: false,
        skip_existing: true,
    }
}

#[test]
fn rejects_invalid_batch_before_writing() {
    let base = temp_test_dir("invalid-batch");
    fs::create_dir_all(&base).unwrap();
    let nested = base.join("Output");
    let settings = test_settings(vec![base.to_string_lossy().into_owned()], &nested);
    let result = run_batch(settings.clone(), &AtomicBool::new(false), |_| {
        panic!("unexpected progress")
    });
    assert_eq!(result.progress.phase, BatchPhase::Error);
    assert!(result.progress.message.unwrap().contains("输出目录不能"));
    assert!(!nested.exists());
    let mut settings = BatchSettings {
        output_dir: base.to_string_lossy().into_owned(),
        concurrency: MAX_CONCURRENCY,
        ..settings
    };
    assert!(validate_settings(&settings).is_ok());
    settings.concurrency += 1;
    assert!(validate_settings(&settings).is_err());
    settings.concurrency = 1;
    settings.quality = 0;
    assert!(validate_settings(&settings).is_err());
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn legacy_crop_and_atomic_config_round_trip() {
    let base = temp_test_dir("settings");
    fs::create_dir_all(&base).unwrap();
    let path = base.join("settings.json");
    fs::write(&path, b"previous").unwrap();
    for value in [
        serde_json::json!({"thumbnail":true,"resizeMode":"fitWidth"}),
        serde_json::json!({"resizeMode":"fillCrop"}),
    ] {
        let settings: BatchSettings =
            serde_json::from_value(migrate_settings_value(value)).unwrap();
        assert_eq!(settings.resize_mode, ResizeMode::FixedCrop);
        write_atomic(&path, &serde_json::to_vec(&settings).unwrap()).unwrap();
        let saved: BatchSettings = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(settings, saved);
    }
    assert_eq!(fs::read_dir(&base).unwrap().count(), 1);
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn preview_pages_include_pdf_but_do_not_decode_it() {
    let base = temp_test_dir("preview-pdf");
    fs::create_dir_all(&base).unwrap();
    let pdf = base.join("sample.PDF");
    fs::write(&pdf, b"placeholder").unwrap();
    let name = pdf.to_string_lossy().into_owned();
    for source in [name.clone(), base.to_string_lossy().into_owned()] {
        let settings = test_settings(vec![source], Path::new(""));
        let page = load_preview_directory_blocking(settings.clone(), None, 0, 1).unwrap();
        assert_eq!(page.entries[0].path, name);
        assert!(render_preview_blocking(settings, name.clone()).is_err());
    }
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn collision_wins_over_cancellation_with_full_queue() {
    let _guard = VIPS_TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap();
    let base = temp_test_dir("batch-collision");
    let mut inputs = Vec::new();
    for dir in ["a", "b"] {
        let path = base.join(dir).join("same.txt");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, dir).unwrap();
        inputs.push(path.to_string_lossy().into_owned());
    }
    inputs.extend(vec![inputs[0].clone(); 24]);
    let mut settings = test_settings(inputs, &base.join("out"));
    settings.copy_non_images = true;
    let report = run_batch(settings, &AtomicBool::new(false), |p| {
        assert_eq!(p.phase, BatchPhase::Processing)
    });
    assert_eq!(report.progress.phase, BatchPhase::Error);
    assert!(report.progress.message.unwrap().contains("输出路径冲突"));
    assert_eq!(report.progress.total, None);
    assert_eq!(report.progress.copied, 1);
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn batch_handles_cancellation_and_mixed_files() {
    let _guard = VIPS_TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap();
    let base = temp_test_dir("batch-mixed");
    let input = base.join("input");
    let output = base.join("output");
    fs::create_dir_all(&input).unwrap();
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/icon.png"),
        input.join("real.png"),
    )
    .unwrap();
    fs::write(input.join("bad.jpg"), b"broken").unwrap();
    fs::write(input.join("other.txt"), b"text").unwrap();
    let mut settings = test_settings(vec![input.to_string_lossy().into_owned()], &output);
    settings.concurrency = 2;
    settings.copy_non_images = true;
    let cancelled = run_batch(settings.clone(), &AtomicBool::new(true), |_| {});
    assert_eq!(cancelled.progress.phase, BatchPhase::Cancelled);
    assert!(!output.exists());
    let report = run_batch(settings, &AtomicBool::new(false), |_| {});
    assert_eq!(report.progress.phase, BatchPhase::Done);
    assert_eq!(report.progress.total, Some(3));
    assert_eq!(report.progress.processed, 3);
    assert_eq!(report.progress.images, 1);
    assert_eq!(report.progress.copied, 1);
    assert_eq!(report.progress.failed, 1);
    assert_eq!(report.failures[0].rel, "bad.jpg");
    assert!(output.join("real.png").is_file());
    assert!(!output.join("bad.jpg").exists());
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn rotated_preview_fits_final_box_and_hides_downsampled_size() {
    let _guard = VIPS_TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap();
    ensure_vips().unwrap();
    let base = temp_test_dir("preview-rotate");
    fs::create_dir_all(&base).unwrap();
    let src = base.join("wide.png");
    VipsImage::black(2000, 100)
        .unwrap()
        .write_to_file(src.to_str().unwrap())
        .unwrap();
    let mut settings = test_settings(vec![src.to_string_lossy().into_owned()], &base);
    settings.resize_mode = ResizeMode::FitBox;
    settings.width = 2000;
    settings.height = 200;
    let preview = super::image::preview_processed_image(&src, &settings).unwrap();
    assert_eq!(preview.width, 2000);
    assert_eq!(preview.bytes, None);
    settings.rotation = Rotation::Rotate90;
    let preview = super::image::preview_processed_image(&src, &settings).unwrap();
    assert_eq!((preview.width, preview.height), (10, 200));
    assert!(preview.bytes.is_some());
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn scan_error_is_not_reported_as_an_empty_directory() {
    let missing = temp_test_dir("missing-root");
    let settings = test_settings(Vec::new(), &missing);
    let result = send_directory_source(
        &mut |_| true,
        &missing,
        None,
        &missing,
        &settings,
        &AtomicBool::new(false),
    );
    assert!(result.is_err());
}
