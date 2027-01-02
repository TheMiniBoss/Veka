using System.Runtime.InteropServices;
using Veka.Interop;

namespace Veka;

/// <summary>The app: its windows, and the thread of its interface.</summary>
public static unsafe class App
{
    private static int mainThread;

    /// <summary>
    /// Shows a window with the view <typeparamref name="T"/>, and returns when the app quits.
    /// <code>App.Run&lt;CounterView&gt;("Counter", 480, 320);</code>
    /// </summary>
    public static void Run<T>(string title, double width = 480, double height = 320) where T : View, new() =>
        Run(new Window(title, () => new T()) { Width = width, Height = height });

    /// <summary>
    /// Runs an app with these windows, and returns when it quits. Those without an <see cref="Window.Id"/> open
    /// at launch; <see cref="OpenWindow"/> opens the others.
    /// </summary>
    public static void Run(params Window[] windows)
    {
        EnterSta();
        EnterMainThread();
        var before = SynchronizationContext.Current;
        SynchronizationContext.SetSynchronizationContext(new MainThreadContext());
        var app = Native.veka_app_new();
        var scratch = new Scratch();
        try
        {
            foreach (var window in windows)
            {
                window.AddTo(app, ref scratch);
            }
            Check(Native.veka_app_run(app));
        }
        finally
        {
            Native.veka_app_free(app);
            scratch.Dispose();
            SynchronizationContext.SetSynchronizationContext(before);
        }
    }

    /// <summary>Quits the app.</summary>
    public static void Quit() => Native.veka_quit_app();

    /// <summary>Opens the window <paramref name="id"/>, or brings it to the front. Call it in an action.</summary>
    public static void OpenWindow(string id)
    {
        var scratch = new Scratch();
        try
        {
            Check(Native.veka_open_window(scratch.Text(id)));
        }
        finally
        {
            scratch.Dispose();
        }
    }

    /// <summary>Closes the window of the action in progress.</summary>
    public static void DismissWindow() => Native.veka_dismiss_window();

    /// <summary>Closes the window <paramref name="id"/>.</summary>
    public static void DismissWindow(string id)
    {
        var scratch = new Scratch();
        try
        {
            Check(Native.veka_dismiss_window_id(scratch.Text(id)));
        }
        finally
        {
            scratch.Dispose();
        }
    }

    /// <summary>
    /// Runs <paramref name="action"/> soon on the thread of the interface, from any thread. After an
    /// <c>await</c> in an action, the code is already there.
    /// </summary>
    public static void RunOnMainThread(Action action) =>
        Native.veka_run_on_main_thread(&Callbacks.InvokeOnce, Callbacks.Own(action));

    /// <summary>Changes states with an animation: <c>App.WithAnimation(Animation.Bouncy, () => open.Value = true)</c>.</summary>
    public static void WithAnimation(Animation animation, Action change)
    {
        var user = Callbacks.Own(change);
        Native.veka_with_animation(null, animation.Native, &Callbacks.Invoke, user);
        GCHandle.FromIntPtr((nint)user).Free();
    }

    /// <summary>
    /// Receives the exceptions of the actions and of the views; the app then goes on. Without it, they stop the
    /// app, as any exception that nobody catches.
    /// </summary>
    public static Action<Exception>? OnException { get; set; }

    internal static bool Handle(Exception exception)
    {
        if (OnException is not { } handler)
        {
            return false;
        }
        handler(exception);
        return true;
    }

    /// <summary>Drag and drop, the clipboard and the file dialogs of Windows need it; <c>[STAThread]</c> cannot be
    /// written on a program without a <c>Main</c>.</summary>
    internal static void EnterSta()
    {
        if (OperatingSystem.IsWindows() && Thread.CurrentThread.GetApartmentState() != ApartmentState.STA)
        {
            Thread.CurrentThread.SetApartmentState(ApartmentState.Unknown);
            Thread.CurrentThread.SetApartmentState(ApartmentState.STA);
        }
    }

    internal static void EnterMainThread() => mainThread = Environment.CurrentManagedThreadId;

    internal static bool IsMainThread => mainThread == Environment.CurrentManagedThreadId;

    /// <summary>A state changes on the thread of the interface, or anywhere before the app runs.</summary>
    internal static void CheckThread()
    {
        if (mainThread != 0 && !IsMainThread)
        {
            throw new InvalidOperationException(
                "a state changes on the thread of the interface: use App.RunOnMainThread, or await in the action");
        }
    }

    internal static void Check(int code)
    {
        if (code != 0)
        {
            throw VekaException.Last();
        }
    }

    /// <summary>What follows an <c>await</c> comes back to the thread of the interface.</summary>
    internal sealed class MainThreadContext : SynchronizationContext
    {
        public override void Post(SendOrPostCallback callback, object? state) => RunOnMainThread(() => callback(state));

        public override void Send(SendOrPostCallback callback, object? state)
        {
            if (IsMainThread)
            {
                callback(state);
                return;
            }
            using var done = new ManualResetEventSlim();
            Exception? error = null;
            RunOnMainThread(() =>
            {
                try
                {
                    callback(state);
                }
                catch (Exception e)
                {
                    error = e;
                }
                finally
                {
                    done.Set();
                }
            });
            done.Wait();
            if (error is not null)
            {
                throw new System.Reflection.TargetInvocationException(error);
            }
        }

        public override SynchronizationContext CreateCopy() => this;
    }
}

/// <summary>The title bar and the borders of a window.</summary>
public enum WindowChrome
{
    /// <summary>Those of the system.</summary>
    System,
    /// <summary>No title bar; macOS keeps its three buttons.</summary>
    Hidden,
    /// <summary>None: the view draws everything.</summary>
    Custom,
}

/// <summary>The material of the system behind a window.</summary>
public enum WindowBackdrop
{
    None,
    Mica,
    MicaAlt,
    Acrylic,
}

/// <summary>A window: its title, and its view.</summary>
public sealed unsafe class Window(string title, Func<Element> content)
{
    /// <summary>A name, for a window that <see cref="App.OpenWindow"/> opens instead of the launch.</summary>
    public string? Id { get; init; }

    /// <summary>The size of the content, in points.</summary>
    public double Width { get; init; } = 480;

    public double Height { get; init; } = 320;

    public double MinWidth { get; init; }

    public double MinHeight { get; init; }

    public bool Resizable { get; init; } = true;

    public WindowChrome Chrome { get; init; }

    /// <summary>With <see cref="WindowChrome.Custom"/>: what the view does not paint shows what is behind.</summary>
    public bool Transparent { get; init; }

    public WindowBackdrop Backdrop { get; init; }

    internal void AddTo(VekaApp* app, ref Scratch scratch)
    {
        var desc = Native.veka_window_desc_default(scratch.Text(title));
        desc.width = (float)Width;
        desc.height = (float)Height;
        desc.min_width = (float)MinWidth;
        desc.min_height = (float)MinHeight;
        desc.resizable = Resizable;
        desc.chrome = (VekaChrome)Chrome;
        desc.transparent = Transparent;
        desc.backdrop = (VekaSystemBackdrop)Backdrop;
        // A window lives as long as the app: its view is never freed.
        var user = Callbacks.Own(content);
        App.Check(Id is null
            ? Native.veka_app_add_window_ex(app, &desc, null, &Build, user)
            : Native.veka_app_window_group(app, scratch.Text(Id), &desc, null, &Build, user));
    }

    [UnmanagedCallersOnly]
    internal static VekaElement* Build(VekaContext* context, void* user)
    {
        try
        {
            return Callbacks.Target<Func<Element>>(user)().Build();
        }
        catch (Exception e) when (App.Handle(e))
        {
            return null;
        }
    }
}
