<p>
  <img src="assets/pictrim-logo.png" alt="PicTrim - 초고속 이미지 처리 도구" width="360">
</p>

[English](../../README.md) | [中文](README.zh-CN.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Français](README.fr.md) | [Deutsch](README.de.md)

PicTrim은 무료 오픈 소스 데스크톱 앱입니다. 여러 이미지의 크기와 형식을 한 번에 바꾸거나 이미지를 자르고 압축하거나 회전할 수 있습니다. PDF에 포함된 이미지를 압축하거나 개별 파일로 추출할 수도 있습니다.

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/nsh-logo-solid-white.svg">
    <img src="assets/nsh-logo-solid-black.svg" alt="" width="20" height="20" align="absmiddle">
  </picture>
  UI는 <a href="https://nsh.dev/">NSH</a>로 구축했습니다.
</p>

**[최신 버전 다운로드](https://github.com/NemoAlex/PicTrim/releases/latest)**

- macOS · Apple Silicon (`arm64.dmg`) / Intel (`x64.dmg`)
- Windows 10 / 11 · `Windows-x64.zip`

macOS 릴리스 빌드는 Developer ID 인증서로 서명되고 Apple 공증을 받습니다. Windows 빌드는 현재 서명되지 않아 처음 실행할 때 SmartScreen 경고가 표시될 수 있습니다. Linux 패키지는 아직 제공하지 않습니다.

![PicTrim – 스크린샷](assets/pictrim-screenshot-ko.png)

## 사용 방법

1. 파일이나 폴더를 추가합니다. JPG, JPEG, JFIF, PNG, WebP, BMP, TIF, TIFF, GIF, PDF를 지원합니다.
2. 출력 폴더를 확인합니다. 처음 추가한 파일이나 폴더와 같은 위치의 `Output` 폴더가 기본값입니다.
3. 크기, 출력 형식(원본, JPG, PNG, WebP), 품질을 설정합니다. 미리 보기에서 처리 전후 이미지를 비교한 뒤 **시작**을 클릭합니다.

초기 설정은 긴 변 최대 2000픽셀, 품질 85, 원본 형식 유지입니다. 작은 이미지는 확대하지 않으며 이미 존재하는 출력 파일은 건너뜁니다.

## PDF 파일 처리

- **원본 형식 유지**를 선택하면 포함된 이미지를 다시 압축하고 텍스트와 벡터 그래픽을 유지한 PDF를 저장합니다. **저장된 PDF에서는 기존 디지털 서명이 무효화됩니다.**
- **JPG, PNG, WebP** 중 하나를 선택하면 포함된 이미지를 개별 파일로 추출합니다. 한 페이지에 이미지가 여러 개 있거나 없을 수도 있습니다. 출력 경로의 예는 `report/page-0001-image-0001.jpg`입니다.

---

[MIT License](../../LICENSE) · [서드 파티 고지](../../THIRD_PARTY_NOTICES.md) · [개발 가이드](../development.md)
