🇺🇸 [English](README.md)

<p align="center">
  <a href="https://github.com/broodwar-live/assets-pipeline#readme">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset=".github/assets/banner-dark.png">
      <img alt="bw-assets: game sprites in, animated PNGs out" src=".github/assets/banner-light.png" width="100%">
    </picture>
  </a>
</p>

[broodwar.live](https://github.com/broodwar-live)를 위한 에셋 추출 파이프라인 — StarCraft: Brood War의 원본 유닛 스프라이트를 게임 데이터에서 추출하여 웹에서 사용할 수 있는 애니메이션 APNG로 변환합니다.

**파이프라인:** `CASC/MPQ → GRP 스프라이트 + 팔레트 → PNG 프레임 → 애니메이션 APNG`

## 법적 고지

이 도구는 Blizzard Entertainment, Inc. / Microsoft Corporation의 자산인 StarCraft: Brood War에서 에셋을 추출합니다. "StarCraft"와 "Brood War"는 Blizzard Entertainment의 등록 상표입니다. 이것은 커뮤니티 팬 프로젝트를 위해 만들어진 무료 오픈소스 비상업적 도구입니다. 이 도구를 사용하려면 StarCraft: Brood War 정품을 소유하고 있어야 합니다.

## 사전 요구 사항

- **Rust** (에디션 2024, stable 툴체인)
- **ffmpeg** (애니메이션 APNG 출력용)
- **StarCraft: Brood War** — SC:Remastered (CASC) 또는 클래식 설치판 (MPQ)
- **CMake** 빌드 도구 (벤더링된 CascLib 컴파일용)

## 빌드

```bash
cargo build --release
```

## 사용법

### 사용 가능한 유닛 목록 보기

```bash
bw-assets list
bw-assets list --race zerg
bw-assets list -r t   # 약어: t, p, z
```

### 단일 유닛 추출

```bash
# SC:Remastered (CASC 저장소 자동 감지)
bw-assets extract marine --game-dir /Applications/StarCraft

# 클래식 MPQ 설치판
bw-assets extract marine --game-dir /path/to/stardat.mpq
```

출력:
```
output/terran/marine/
  frames/
    marine_0000.png ... marine_0228.png
  marine.apng
```

### 전체 42개 유닛 추출

```bash
bw-assets extract-all --game-dir /Applications/StarCraft
```

### PNG만 추출 (애니메이션 조립 생략)

```bash
bw-assets extract marine --png-only
```

### CASC 저장소 검색

```bash
bw-assets search "*.grp" --game-dir /Applications/StarCraft
bw-assets search "unit\\terran\\*"
```

### 상세 로깅

```bash
RUST_LOG=debug bw-assets extract marine
```

## 아키텍처

```
src/
├── main.rs          CLI (clap) — list, extract, extract-all, search
├── lib.rs           공개 API
├── casc/
│   ├── mod.rs       CASC 저장소 리더 (CascLib FFI)
│   └── ffi.rs       최소한의 CascLib C FFI 바인딩
├── mpq/mod.rs       MPQ 아카이브 리더 (`mpq` 크레이트 래핑)
├── grp/mod.rs       GRP 스프라이트 디코더 (커스텀 RLE 구현)
├── palette/mod.rs   WPE + PCX 팔레트 로더
├── manifest.rs      유닛 이름 → GRP 경로 매핑 (42개 유닛)
└── export/mod.rs    PNG 프레임 내보내기 + ffmpeg APNG 조립

vendor/
└── CascLib/         벤더링된 CascLib (git 서브모듈, MIT 라이선스)
```

### 저장소 백엔드

이 도구는 저장소 형식을 자동으로 감지합니다:

- **CASC** (SC:Remastered) — FFI를 통해 벤더링된 [CascLib](https://github.com/ladislav-zezula/CascLib)를 사용합니다. `Data/` 디렉토리 존재 여부로 CASC를 감지합니다.
- **MPQ** (클래식 1.16.1) — [`mpq`](https://crates.io/crates/mpq) 크레이트를 사용합니다. `--game-dir`이 `.mpq` 파일을 가리킬 때 활성화됩니다.

### 파일 형식

#### GRP (Graphic Resource)

BW의 스프라이트 형식입니다. 각 GRP에는 유닛의 모든 애니메이션 프레임이 포함되어 있습니다.

| 섹션 | 크기 | 설명 |
|------|------|------|
| 헤더 | 6바이트 | 프레임 수 (u16), 캔버스 너비 (u16), 캔버스 높이 (u16) |
| 프레임 헤더 | 각 8바이트 | x/y 오프셋 (u8), 너비/높이 (u8), 데이터 오프셋 (u32) |
| 프레임 데이터 | 가변 길이 | 라인 오프셋 테이블 (행당 u16) + RLE 스캔라인 |

**RLE 인코딩** (스캔라인 단위):
- `0x80-0xFF`: 투명 런 — `(byte & 0x7F)`만큼 투명 픽셀
- `0x40-0x7F`: 반복 런 — 다음 바이트를 `(byte & 0x3F)`회 반복
- `0x00-0x3F`: 리터럴 런 — 다음 `(byte & 0x3F)`바이트가 원시 팔레트 인덱스

#### 팔레트

- **WPE**: 256색 팔레트, 1024바이트 (256 × RGBX). 클래식 MPQ에서 사용됩니다.
- **PCX**: PCX 트레일러에 내장된 유닛 팔레트 — 마지막 769바이트: `0x0C` 마커 + 256 × RGB. SC:R CASC에서 사용됩니다 (`game\tunit.pcx`).

### 유닛 GRP 네이밍

BW는 많은 유닛에 인게임 이름 대신 내부 코드네임을 사용합니다:

| 유닛 | GRP 파일명 | 코드네임 |
|------|-----------|---------|
| Wraith | `phoenix.grp` | Phoenix |
| Battlecruiser | `battlecr.grp` | — |
| Science Vessel | `wessel.grp` | — |
| Valkyrie | `bomber.grp` | Bomber |
| High Templar | `templar.grp` | — |
| Dark Templar | `dtemplar.grp` | — |
| Reaver | `trilob.grp` | Trilobyte |
| Observer | `witness.grp` | Witness |
| Scourge | `avenger.grp` | Avenger |
| Lurker | `lurker.grp` | — |

### 플레이어 색상

팔레트 인덱스 8-15는 **플레이어 색상 슬롯**입니다. 게임 내에서 BW는 이 인덱스를 플레이어의 팀 색상(빨강, 파랑, 청록 등)으로 리매핑합니다. 추출된 스프라이트에서는 마젠타/핑크로 표시되며 이는 정상적인 동작입니다. 플레이어 색상 리매핑은 향후 작업으로 예정되어 있습니다.

## 향후 작업

- [ ] 플레이어 색상 리매핑 (인덱스 8-15에 팀 색상 적용)
- [ ] 프레임 범위 선택 (대기, 이동, 공격 애니메이션만 추출)
- [ ] `iscript.bin`의 애니메이션 메타데이터
- [ ] 건물 스프라이트 (구조물)
- [ ] 스프라이트 시트 출력 (단일 이미지 그리드)
- [ ] AVIF 출력 (ffmpeg에 `libaom-av1` 필요)
