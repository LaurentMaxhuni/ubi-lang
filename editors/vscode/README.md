# Ubi for VS Code

Open the Ubi project root, save the file and put the cursor on an exported
`test_` name. **Ubi: Run Test at Cursor** runs that test in the task terminal
using a CLI with `ubi test --function` support.

Build the compiler from the repository root with **cargo build --release**.
In this directory run **npm ci** and **npm run package**. Install
**target/ubi-lang.vsix** from the repository root using **Extensions → Install from VSIX**.

In user settings, set **Ubi › Server Path** to the absolute path of
the built executable (on Windows, the file ends in **target\release\ubi.exe**).
The default uses **ubi** on PATH. Reload the window and open a trusted folder
containing .ubi files. The extension starts **ubi lsp** over stdio.

Use **Go to Definition**, **Hover**, **Trigger Suggest** and **Format Document**.
Compiler diagnostics appear in **Problems** as you edit.
