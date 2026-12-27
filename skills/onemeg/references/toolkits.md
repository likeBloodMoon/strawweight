# Choosing a toolkit against the budget

Pick by what the toolkit brings with it. The order below is from lightest to
heaviest.

## Measured

The same window built four ways, plus two programs that ship with Windows,
weighed by onemeg:

<!-- comparison:start -->
| Program | Shipped size | Idle memory | Processes |
|---|---|---|---|
| **Jot (native controls)** | **136 KB** | **1.20 MB** | 1 |
| Notepad, as shipped on that machine | 352 KB | 2.09 MB | 1 |
| Empty Windows Forms window (.NET, runtime not counted) | 177 KB | 4.86 MB | 1 |
| Paint, as shipped on that machine | 856 KB | 7.82 MB | 1 |
| Empty window hosting the system web view (WebView2) | 2.32 MB | 57.44 MB | 7 |
| Empty Electron window | 358 MB | 57.86 MB | 4 |

From [one CI run](https://github.com/likeBloodMoon/strawweight/actions/runs/51872710306) on GitHub's `windows-latest` machine.
<!-- comparison:end -->

Everything that draws with the system's own controls is under 10 MB at
rest. Everything that brings a browser engine is near 60 MB before it shows
anything, which is over the at-rest limit of the utility, document and media
classes. Only the studio class, or a memory limit the human sets, has room for
it.

These are six readings on one machine. For any toolkit not in the table,
weigh an empty window before you commit to it.

## 1. The operating system's own controls

Win32 windows, edit boxes, list views, tree views, menus, common dialogs.
The code for them is already in memory for every program on the machine, so
your app pays for its own data and little else, and ships no UI code at all.

- **How:** Rust with hand-declared calls or the `windows-sys` bindings
  (declarations only, nothing at run time); C or C++ with the Windows SDK;
  Zig; Go's `syscall` if you accept Go's runtime in the file size.
- **Cost:** the look is the system's look. Custom-drawn interfaces are your
  own work.
- **Fits:** every class. This is the route the recipe takes.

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
- **Fits:** the file limit is the hard one in the utility class. Weigh an
  empty window first.

## 4. Toolkits that draw on the GPU

Immediate-mode and retained toolkits that open a GPU surface.

- **Watch:** a graphics device, swap chain buffers and shader caches are
  charged to the process before any content exists. Many repaint every
  frame unless told not to, which fails the idle-CPU budget.
- **Fits:** rarely within the utility class's memory. If the human wants
  this look, the budget conversation comes first.

## 5. A system web view

The app is a small native shell around the web view the system provides
(WebView2 on Windows, WebKit elsewhere).

- **The trap:** the shell's file is small, so it looks light. The web view
  runs as several processes of its own. They are started by the app, so the
  scale counts them, and they are a browser engine.
- **Fits:** the studio class, or a limit of the human's own. The measured
  shell in the table idles near 60 MB across several processes, as heavy as
  Electron. The other classes allow 25 MB at most.

## 6. A bundled browser engine or a managed runtime

Shipping a browser with the app, or a self-contained build of a managed
runtime.

- **Fits:** the studio class, or limits of the human's own. The empty
  Electron window in the table ships at hundreds of megabytes and idles near
  60 MB. For anything lighter it is out before the first line. If the human
  wants it anyway, that decides the limits: ask before you build.

## What decides it

Two questions settle most choices:

1. **Does it bring its own renderer?** Yes costs file size and memory.
2. **Does it start other processes?** Yes means their memory is yours.

If both answers are no, the budget is realistic. If either is yes, weigh an
empty window and look at the number before going further.

A third question decides how the app behaves at work, and no toolkit
answers it for you:

3. **Can it show a long list or a large document without holding all of
   it?** Look for a virtual list and for a way to draw only what is
   visible. `discipline.md` explains why.

## Languages

The language matters less than what gets linked.

- **Rust, C, C++, Zig:** no runtime to pay for. Size depends on
  dependencies and the release profile.
- **Go:** the runtime and garbage collector add a fixed amount to the file
  and to memory. Weigh a hello-window.
- **C# and other managed languages:** fine when the runtime is already on
  the machine and you are allowed to rely on it; that is a deployment
  decision for the human. The empty Windows Forms window in the table is
  built that way: small on disk, a few megabytes in memory. Self-contained
  builds carry the runtime and do not fit the utility class on disk.
- **Scripting languages with a bundled interpreter:** the interpreter is
  the app's size.
