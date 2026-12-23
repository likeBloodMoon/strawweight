# Choosing a toolkit against the budget

Pick by what the toolkit brings with it. The order below is from lightest to
heaviest. It is a ranking of causes, not a table of numbers: weigh an empty
window in the toolkit you are considering before you commit to it. Measured
baselines will be added here as they are taken in public CI runs.

## 1. The operating system's own controls

Win32 windows, edit boxes, list views, tree views, menus, common dialogs.
The code for them is already in memory for every program on the machine, so
your app pays for its own data and little else, and ships no UI code at all.

- **How:** Rust with hand-declared calls or the `windows-sys` bindings
  (declarations only, nothing at run time); C or C++ with the Windows SDK;
  Zig; Go's `syscall` if you accept Go's runtime in the file size.
- **Cost:** the look is the system's look. Custom-drawn interfaces are your
  own work.
- **Fits the default budget:** yes. This is the route the recipe takes.

## 2. Small native libraries that draw with the system

Thin wrappers over the system's controls or its 2D drawing (GDI, Direct2D
through the system DLLs). They add their own code to the file but no
separate rendering stack.

- **Check:** file size after linking. Some pull in more than they look.
- **Fits:** usually, weigh it.

## 3. Toolkits that draw everything themselves on the CPU

They ship their own widgets, text layout and rasteriser. Everything on
screen is their code and their memory.

- **Watch:** file size from the bundled renderer and fonts; memory from
  glyph caches and a full-window pixel buffer, which grows with window size
  and screen density.
- **Fits:** the file budget is the hard one. Weigh an empty window first.

## 4. Toolkits that draw on the GPU

Immediate-mode and retained toolkits that open a GPU surface.

- **Watch:** a graphics device, swap chain buffers and shader caches are
  charged to the process before any content exists. Many repaint every
  frame unless told not to, which fails the idle-CPU budget.
- **Fits:** rarely within the default memory budget. If the human wants
  this look, the budget conversation comes first.

## 5. A system web view

The app is a small native shell around the web view the system provides
(WebView2 on Windows, WebKit elsewhere).

- **The trap:** the shell's file is small, so it looks light. The web view
  runs as several processes of its own. They are started by the app, so the
  scale counts them, and they are a browser engine.
- **Fits:** the file budget, yes. The memory budget, no.

## 6. A bundled browser engine or a managed runtime

Shipping a browser with the app, or a self-contained build of a managed
runtime.

- **Fits:** neither budget. Out before the first line.

## What decides it

Two questions settle most choices:

1. **Does it bring its own renderer?** Yes costs file size and memory.
2. **Does it start other processes?** Yes means their memory is yours.

If both answers are no, the budget is realistic. If either is yes, weigh an
empty window and look at the number before going further.

## Languages

The language matters less than what gets linked.

- **Rust, C, C++, Zig:** no runtime to pay for. Size depends on
  dependencies and the release profile.
- **Go:** the runtime and garbage collector add a fixed amount to the file
  and to memory. Weigh a hello-window.
- **C# and other managed languages:** fine when the runtime is already on
  the machine and you are allowed to rely on it; that is a deployment
  decision for the human. Self-contained builds do not fit.
- **Scripting languages with a bundled interpreter:** the interpreter is
  the app's size.
