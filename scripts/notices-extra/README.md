# Licence texts that are not inside the installed packages

`scripts/notices.py` takes every text from the packages on this machine. These are the exceptions, each copied from its official
source (2 December 2026), unchanged except line endings and trailing spaces:

| file | for | source |
|---|---|---|
| webview2-rs-LICENSE.txt | the crates webview2-com, webview2-com-sys (their published packages have no licence file) | https://raw.githubusercontent.com/wravery/webview2-rs/main/LICENSE |
| webview2-sdk-LICENSE.txt | WebView2LoaderStatic.lib (Microsoft WebView2 SDK), linked into noon-editor.exe by webview2-com-sys | https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3650.58/License (the same text on 1.0.4370.26), read from the HTML page, not from the .nupkg |
| expat-2.7.3-LICENSE.txt | Expat in CPython 3.14.3 (pyexpat.pyd) | https://raw.githubusercontent.com/libexpat/libexpat/R_2_7_3/expat/COPYING |
| mpdecimal-4.0.0-COPYRIGHT.txt | libmpdec in CPython 3.14.3 (_decimal.pyd) | COPYRIGHT.txt in https://www.bytereef.org/software/mpdecimal/releases/mpdecimal-4.0.0.tar.gz |
| openssl-3.0.18-LICENSE.txt | OpenSSL DLLs in CPython 3.14.3 | https://raw.githubusercontent.com/openssl/openssl/openssl-3.0.18/LICENSE.txt |
| z3-LICENSE.txt | z3.exe, copied beside the editor by `editor/dist-files.ps1` (not through notices.py) | https://raw.githubusercontent.com/Z3Prover/z3/master/LICENSE.txt (compared again 3 December 2026: same) |

Two more are taken from elsewhere on this machine (see `SAME_TEXT` in notices.py): alloc-stdlib uses the LICENSE of alloc-no-stdlib
(same repository, same authors, same declared licence), and selectors (MPL-2.0) uses the official MPL-2.0 text in this folder (MPL-2.0.txt).
