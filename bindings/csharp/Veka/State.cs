using Veka.Interop;

namespace Veka;

/// <summary>A state, whatever its type: a view finds its own again when it is built again.</summary>
internal interface IState
{
    /// <summary>The view that keeps it; null as long as no view has it in a field.</summary>
    object? Owner { get; set; }

    /// <summary>Takes the value of <paramref name="other"/>, and follows it from now on.</summary>
    void Adopt(IState other);
}

/// <summary>
/// A value kept by a view. Changing it builds again the views that read it.
/// <code>readonly State&lt;int&gt; clicks = new(0);</code>
/// Several views may also read a state kept elsewhere, in a model for instance.
/// </summary>
public sealed class State<T>(T value) : IState
{
    private Cell cell = new(value);

    /// <summary>The value. It is changed on the thread of the interface: see <see cref="App.RunOnMainThread"/>.</summary>
    public T Value
    {
        get
        {
            cell.Read();
            return cell.Value;
        }
        set
        {
            App.CheckThread();
            if (!EqualityComparer<T>.Default.Equals(cell.Value, value))
            {
                cell.Value = value;
                cell.Changed();
            }
        }
    }

    /// <summary>For a control, which reads the state and changes it: <c>Toggle("Sound", sound.Binding)</c>.</summary>
    public Binding<T> Binding => new(() => Value, v => Value = v);

    /// <summary>Changes an object in place, a list for instance: <c>names.Mutate(n =&gt; n.Add("Ada"))</c>.</summary>
    public void Mutate(Action<T> change)
    {
        App.CheckThread();
        change(cell.Value);
        cell.Changed();
    }

    object? IState.Owner
    {
        get => cell.Owner;
        set => cell.Owner = value;
    }

    void IState.Adopt(IState other) => cell = ((State<T>)other).cell;

    /// <summary>The value, and the views that read it.</summary>
    private sealed unsafe class Cell(T value)
    {
        private VekaShared* readers;

        internal T Value = value;
        internal object? Owner;

        internal void Read()
        {
            if (App.IsMainThread)
            {
                if (readers is null)
                {
                    readers = Native.veka_shared_new();
                }
                Native.veka_shared_read(readers);
            }
        }

        internal void Changed()
        {
            if (readers is not null)
            {
                Native.veka_shared_changed(readers);
            }
        }

        ~Cell()
        {
            // Veka keeps the readers on the thread of the interface.
            if (readers is not null)
            {
                Native.veka_run_on_main_thread(&Callbacks.FreeShared, readers);
            }
        }
    }
}
