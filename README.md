# Filnfol

![Rust 1.101 or later](https://img.shields.io/badge/Rust-1.101+-B7410E?logo=rust)
![Platform: Windows](https://img.shields.io/badge/Platform-Windows-000080)
![First released in 1997](https://img.shields.io/badge/First_released_in-1997-CC8800)
![License: MIT](https://img.shields.io/github/license/TheHelloWorldWriter/Filnfol?cacheSeconds=86400)
![GitHub Release](https://img.shields.io/github/v/release/TheHelloWorldWriter/Filnfol?cacheSeconds=3600)
![GitHub Downloads](https://img.shields.io/github/downloads/TheHelloWorldWriter/Filnfol/total?cacheSeconds=86400)

Filnfol ("Files 'n' Folders") is a small Windows app for browsing a drive and seeing the size, attributes and dates of your files and folders, and how much of the drive they take. Select a folder, and Filnfol starts counting everything in it right away, so you see how large it really is. You can change the attributes and dates too.

It's a rewrite of Files and Folders, one of the first apps I built in Delphi, back in 1997, for Windows 95. Today it's written in Rust, with GPUI and GPUI Kit, but the idea is the same: one small window, with your folders on the left and what there is to know about them on the right.

<p align="center">
  <img src="docs/images/filnfol-main-window-screenshot.png" width="720" alt="The Filnfol window in silver and navy, with the folders of drive C on the left. The Pictures folder is selected, and the Properties tab shows its size, its size on disk, its share of the drive and what it contains, below a bar with the space it takes">
</p>

## What it does

Choose a drive, then select a folder or a file in the tree:

| Tab | What it's for |
|---|---|
| **Properties** | See the type, size, size on disk and share of the drive, the number of files and folders in a folder, and the short MS-DOS name if there is one |
| **Attributes** | See and change archive, hidden, read-only and system |
| **Dates** | See and change when it was created, modified and last accessed |

Folders are counted as soon as you select them, and the numbers climb while the count runs. For the drive itself, you see the capacity, the used and free space, and the clusters.

The Edit menu copies the name, the path or all the details as text.

Filnfol doesn't open, copy, move or delete your files. It changes only attributes and dates, and only when you tell it to.

### Things to know

- Folder sizes follow the rules of File Explorer. Links to other folders are not counted, and tiny files that Windows keeps in the file table of the drive take 0 bytes on disk.
- When some folders can't be opened, or exist only online, Filnfol tells you how many are missing from the total.
- Hidden and system files are always shown.
- Many drives don't store MS-DOS names. Filnfol shows one only when it's different from the real name.

## Download

<p>
  <a href="https://github.com/TheHelloWorldWriter/Filnfol/releases/latest">
    <img alt="Download Filnfol from GitHub Releases" src="https://img.shields.io/badge/Download-from_GitHub_Releases-181717?style=for-the-badge&logo=github">
  </a>
</p>

Filnfol runs on 64-bit Windows 11 and Windows 10, and needs nothing else installed. There are two editions of the same app:

| Edition | File | Where it keeps its settings |
|---|---|---|
| **Installer** | `Filnfol-...-setup.exe` | In your user profile, in `%LocalAppData%\The Hello World Writer\Filnfol` |
| **Portable** | `Filnfol-...-portable.zip` | In its own folder, so you can carry it on a USB drive |

The files are not signed, so Windows SmartScreen may warn you when you run them. To continue, choose **More info**, then **Run anyway**.

## From 1997 to today

I built Files and Folders in Delphi 3, for Windows 95. The dated copies I kept show most of it coming together in six days in August 1997: the tree, the tabs, the folder sizes counted in the background, and the dialog for changing dates. Version 1.0 followed on October 30, with this description:

> A utility that allows you to browse your files and folders, change their attributes and creation/modify/access dates, find out how much space they occupy (with or without taking in consideration the cluster size), see their long name, alternate 8.3 name, type, associated icon, etc. Very easy to use.

<p align="center">
  <img src="docs/images/files-and-folders-1997-screenshot.png" width="474" alt="Files and Folders 1.0 on Windows 95, with the Windows folder selected in the tree and its size, actual size and contents on the Properties tab">
  <br><em>Files and Folders 1.0, in 1997</em>
</p>

Twenty-nine years later, in December 2026, it's back with a shorter name, rewritten from scratch in Rust. The old description still fits, and the window is still silver and navy, but now you can resize it, and it has a dark mode. The [release notes of 2.0.0](https://github.com/TheHelloWorldWriter/Filnfol/releases/tag/v2.0.0) list what else is new.

## Building and running

Filnfol is written in [Rust](https://www.rust-lang.org/) with [GPUI](https://github.com/zed-industries/gpui), the UI framework of the Zed editor, and [GPUI Kit](https://gpui-kit.com/). To build it, you need Windows, [Rust 1.101 or later](https://rustup.rs/) and the [Visual Studio C++ build tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/).

```
git clone https://github.com/TheHelloWorldWriter/Filnfol.git
cd Filnfol
cargo run
```

The first build takes a few minutes. Run the tests with `cargo test`.

`cargo build --release` makes the small exe, about 10 MB, in `target\release\filnfol.exe`. To make the installer and the portable zip too, run `distribution\make_release.ps1` in PowerShell 7, with [Inno Setup 7](https://jrsoftware.org/isinfo.php) installed. They go to `target\distribution`.

## Source layout

```
crates/
  filnfol-core/       reads and changes drives, folders and files, without any UI
  filnfol/            the app: the window, the tree, the tabs and the dialogs
distribution/
  make_release.ps1    builds the exe and packs both editions
  common/             collects the files that both editions contain
  installer/          the setup program and its readme
  portable/           the portable zip and its readme
docs/
  images/             screenshots for this page
```

## Feedback

If you find a problem or have an idea, [open an issue](https://github.com/TheHelloWorldWriter/Filnfol/issues) or [write to me](https://www.thehelloworldwriter.com/contact/). And if you like Filnfol, feel free to drop a star here on GitHub.

## License

Filnfol is licensed under the [MIT License](LICENSE).

---

Made with ❤️ in Oradea, Romania<br>
[https://www.thehelloworldwriter.com](https://www.thehelloworldwriter.com)
