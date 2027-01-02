using System.Collections.Concurrent;
using System.Diagnostics.CodeAnalysis;
using System.Reflection;
using System.Runtime.InteropServices;
using Veka.Interop;

namespace Veka;

/// <summary>
/// A view of your own: its states in fields, and <see cref="Body"/>, which Veka calls again when one of the
/// states it read changes.
/// <code>
/// class CounterView : View
/// {
///     readonly State&lt;int&gt; clicks = new(0);
///
///     protected override Element Body() =>
///         Button($"Clicks: {clicks.Value}", () => clicks.Value++);
/// }
/// </code>
/// The view around may make a new object each time it is built: the states of the fields keep their values.
/// To share a state with a view, give it a <see cref="Binding{T}"/>.
/// </summary>
[DynamicallyAccessedMembers(DynamicallyAccessedMemberTypes.PublicFields | DynamicallyAccessedMemberTypes.NonPublicFields)]
public abstract unsafe class View : Element
{
    private static readonly ConcurrentDictionary<Type, (ulong Number, FieldInfo[] States)> Kinds = new();
    private static long lastNumber;

    protected abstract Element Body();

    internal override VekaElement* Build() =>
        Check(Native.veka_view_owned(KindOf(this).Number, &BuildBody, Callbacks.Own(this), &Callbacks.Free));

    private static (ulong Number, FieldInfo[] States) KindOf(View view)
    {
        var type = view.GetType();
        return Kinds.TryGetValue(type, out var kind)
            ? kind
            : Kinds.GetOrAdd(type, ((ulong)Interlocked.Increment(ref lastNumber), StatesOf(type)));
    }

    /// <summary>The fields that hold a state, those of its base classes too.</summary>
    [UnconditionalSuppressMessage("Trimming", "IL2070", Justification = "The attribute of View keeps the fields of each class that derives from it.")]
    [UnconditionalSuppressMessage("Trimming", "IL2075", Justification = "As above, for the base classes.")]
    private static FieldInfo[] StatesOf(Type type)
    {
        var states = new List<FieldInfo>();
        for (var t = type; t is not null && t != typeof(View); t = t.BaseType)
        {
            states.AddRange(t
                .GetFields(BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.DeclaredOnly)
                .Where(f => typeof(IState).IsAssignableFrom(f.FieldType)
                    // A parameter of the constructor: the state of another view.
                    && !f.Name.EndsWith(">P", StringComparison.Ordinal)));
        }
        return [.. states];
    }

    [UnmanagedCallersOnly]
    private static VekaElement* BuildBody(VekaContext* context, void* user)
    {
        try
        {
            var view = Callbacks.Target<View>(user);
            var first = Callbacks.Target<View>(
                Native.veka_state_object(context, Callbacks.Own(view), &Callbacks.Free));
            view.KeepStates(first);
            return view.Body().Build();
        }
        catch (Exception e) when (App.Handle(e))
        {
            return null;
        }
    }

    /// <summary>The states of this object become those of the first object built at this place.</summary>
    private void KeepStates(View first)
    {
        foreach (var field in KindOf(this).States)
        {
            if (field.GetValue(first) is not IState kept)
            {
                continue;
            }
            kept.Owner ??= first;
            // The state of another view, received by the constructor, is not its own.
            if (this != first && kept.Owner == first && field.GetValue(this) is IState { Owner: null } mine)
            {
                mine.Adopt(kept);
            }
        }
    }
}
