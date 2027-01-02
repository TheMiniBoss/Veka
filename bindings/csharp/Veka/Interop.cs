using System.Reflection;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Text;
using Veka.Interop;

// The types of veka.h are the same in C#: nothing to convert.
[assembly: DisableRuntimeMarshalling]

namespace Veka;

/// <summary>An error of Veka: a wrong parameter, a missing file, no graphics card…</summary>
public sealed class VekaException(string message) : Exception(message)
{
    internal static unsafe VekaException Last() =>
        new(Utf8.Read(Native.veka_last_error()) ?? "unknown error of Veka");
}

internal static unsafe class Utf8
{
    /// <summary>A literal (<c>"x"u8</c>): it never moves, and C# puts a zero after it.</summary>
    internal static byte* Literal(ReadOnlySpan<byte> literal) =>
        (byte*)Unsafe.AsPointer(ref MemoryMarshal.GetReference(literal));

    internal static string? Read(byte* text) => Marshal.PtrToStringUTF8((nint)text);
}

/// <summary>What a call to Veka needs until it returns: texts in UTF-8, arrays, and objects to free.</summary>
internal unsafe struct Scratch : IDisposable
{
    private List<(nint Pointer, Kind Kind)>? held;

    private enum Kind { Memory, Paint, Theme, Transition, Material }

    private void Hold(void* pointer, Kind kind) => (held ??= []).Add(((nint)pointer, kind));

    internal T* Array<T>(int count) where T : unmanaged
    {
        var p = NativeMemory.AllocZeroed((nuint)Math.Max(count, 1), (nuint)sizeof(T));
        Hold(p, Kind.Memory);
        return (T*)p;
    }

    /// <summary>A copy in UTF-8, ended by a zero. NULL for <c>null</c>.</summary>
    internal byte* Text(string? text)
    {
        if (text is null)
        {
            return null;
        }
        var length = Encoding.UTF8.GetByteCount(text);
        var p = Array<byte>(length + 1);
        Encoding.UTF8.GetBytes(text, new Span<byte>(p, length));
        // A zero inside would cut the text.
        new Span<byte>(p, length).Replace((byte)0, (byte)' ');
        return p;
    }

    internal VekaPaint* Free(VekaPaint* p) { Hold(p, Kind.Paint); return p; }

    internal VekaTheme* Free(VekaTheme* p) { Hold(p, Kind.Theme); return p; }

    internal VekaTransition* Free(VekaTransition* p) { Hold(p, Kind.Transition); return p; }

    internal VekaMaterial* Free(VekaMaterial* p) { Hold(p, Kind.Material); return p; }

    public void Dispose()
    {
        if (held is null)
        {
            return;
        }
        foreach (var (pointer, kind) in held)
        {
            switch (kind)
            {
                case Kind.Memory: NativeMemory.Free((void*)pointer); break;
                case Kind.Paint: Native.veka_paint_free((VekaPaint*)pointer); break;
                case Kind.Theme: Native.veka_theme_free((VekaTheme*)pointer); break;
                case Kind.Transition: Native.veka_transition_free((VekaTransition*)pointer); break;
                case Kind.Material: Native.veka_material_free((VekaMaterial*)pointer); break;
            }
        }
        held = null;
    }
}

/// <summary>The C# objects given to Veka, as the <c>user</c> of its functions, and the functions it calls back.</summary>
internal static unsafe class Callbacks
{
    /// <summary>A pointer that keeps <paramref name="target"/> alive until <see cref="Free"/>.</summary>
    internal static void* Own(object target) => (void*)GCHandle.ToIntPtr(GCHandle.Alloc(target));

    internal static T Target<T>(void* user) where T : class =>
        (T)GCHandle.FromIntPtr((nint)user).Target!;

    [UnmanagedCallersOnly]
    internal static void Free(void* user) => GCHandle.FromIntPtr((nint)user).Free();

    [UnmanagedCallersOnly]
    internal static void FreeShared(void* shared) => Native.veka_shared_free((VekaShared*)shared);

    [UnmanagedCallersOnly]
    internal static void Invoke(VekaContext* context, void* user)
    {
        try
        {
            Target<Action>(user)();
        }
        catch (Exception e) when (App.Handle(e))
        {
        }
    }

    /// <summary>As <see cref="Invoke"/>, once: frees <paramref name="user"/>.</summary>
    [UnmanagedCallersOnly]
    internal static void InvokeOnce(void* user)
    {
        var handle = GCHandle.FromIntPtr((nint)user);
        var action = (Action)handle.Target!;
        handle.Free();
        try
        {
            action();
        }
        catch (Exception e) when (App.Handle(e))
        {
        }
    }
}

internal static unsafe class Library
{
    /// <summary>
    /// The library of the package, next to the app; otherwise the one of the SDK that Veka installs
    /// (<c>VEKA_SDK</c>).
    /// </summary>
    [ModuleInitializer]
    [System.Diagnostics.CodeAnalysis.SuppressMessage("Usage", "CA2255", Justification = "Before any call to Veka.")]
    internal static void Initialize() =>
        NativeLibrary.SetDllImportResolver(typeof(Library).Assembly, Resolve);

    private static nint Resolve(string name, Assembly assembly, DllImportSearchPath? path)
    {
        if (name != "veka")
        {
            return 0;
        }
        if (!NativeLibrary.TryLoad(name, assembly, path, out var library))
        {
            var file = OperatingSystem.IsWindows() ? "veka.dll" : OperatingSystem.IsMacOS() ? "libveka.dylib" : "libveka.so";
            var sdk = Environment.GetEnvironmentVariable("VEKA_SDK");
            if (string.IsNullOrEmpty(sdk) || !NativeLibrary.TryLoad(Path.Combine(sdk, "lib", file), out library))
            {
                throw new DllNotFoundException(
                    $"{file} was not found: reference the Veka package, or install the SDK from Veka (it sets VEKA_SDK).");
            }
        }
        // The types of C# are those of one version of veka.h.
        var version = (delegate* unmanaged<byte*>)NativeLibrary.GetExport(library, "veka_version");
        var found = Version.Parse(Utf8.Read(version())!);
        var expected = assembly.GetName().Version!;
        if (found.Major != expected.Major || found.Minor != expected.Minor)
        {
            throw new VekaException($"this package needs Veka {expected.Major}.{expected.Minor}, and the library is {found}");
        }
        return library;
    }
}
