Filnfol - Portable edition
==========================

Version {version}

Browse a drive and inspect its files and folders.

Filnfol ("Files 'n' Folders") is a small Windows app that shows the size,
attributes and dates of your files and folders, and the space on your drives.
It is a rewrite of Files and Folders 1.0, an app I released for Windows 95 in
1997.

- See how large a folder really is, how much space it takes on the disk, and
  its share of the drive.
- See the type of a file or folder, and its short MS-DOS name if it has one.
- See the capacity, free space and clusters of a drive.
- See and change the attributes of a file or folder: archive, hidden,
  read-only and system.
- See and change the dates when it was created, modified and last accessed.
- Copy the name, the path or all the details as text.

Filnfol does not open, copy, move or delete your files. It changes only
attributes and dates, and only when you tell it to.


Running Filnfol
---------------

No installation is needed. Extract all the files into a folder of your
choice, then run filnfol.exe.


Settings
--------

This copy keeps its settings in Filnfol.settings.json, beside filnfol.exe,
so they travel with the folder. Put the folder where you can write to, such
as a USB drive or your Documents folder.

Do not delete Filnfol.settings.json: without it, Filnfol keeps its settings
in your Windows user profile instead.


Updating and removing
---------------------

To update, replace filnfol.exe with the new one. Keep your own
Filnfol.settings.json, because the one in the zip file is empty.

To remove Filnfol, close it and delete its folder.


System requirements
-------------------

Windows 10 or Windows 11, 64-bit.


More information
----------------

Website: https://www.thehelloworldwriter.com/filnfol/
Help:    https://www.thehelloworldwriter.com/filnfol/help/
Source:  https://github.com/TheHelloWorldWriter/Filnfol
Contact: https://www.thehelloworldwriter.com/contact/

If you find a problem, please tell me through the contact page.


License
-------

Filnfol is free and open source, under the MIT License. See LICENSE.txt.

Copyright (c) 1997-2026 The Hello World Writer


Acknowledgements
----------------

Filnfol is built with these open-source projects:

- GPUI, by Zed Industries (Apache License 2.0)
  https://github.com/zed-industries/gpui
- GPUI Kit, by Longbridge (Apache License 2.0)
  https://github.com/longbridge/gpui-kit
- Lucide icons, by Lucide Icons and Contributors (ISC License), partly from
  Feather, by Cole Bemis (MIT License)
  https://lucide.dev/license
- Rust and many Rust libraries, each under its own license. The full list is
  in Cargo.lock in the source code.

Apache License 2.0: https://www.apache.org/licenses/LICENSE-2.0
