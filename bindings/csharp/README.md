# Veka in C#

Windows and macOS apps in C# (.NET 10), with the views of Veka written as in SwiftUI.

```csharp
using Veka;
using static Veka.UI;

App.Run<CounterView>("Counter", 480, 320);

class CounterView : View
{
    readonly State<int> clicks = new(0);

    protected override Element Body() =>
        VStack(spacing: 16,
            Text("Hello Veka").Font(Font.Title),
            Button($"Clicks: {clicks.Value}", () => clicks.Value++))
        .Padding(24);
}
```

- **Views**: a class that derives from `View`, its states in fields. `Body` is called again when a state it read changes.
  The states keep their values when the view around is built again.
- **States**: `State<T>`. `state.Value` reads and changes it, `state.Binding` gives it to a control
  (`Toggle("Sound", sound.Binding)`), and `state.Mutate(list => list.Add(x))` changes an object in place.
- **Lists of views**: `ForEach(names, n => Text(n), id: n => n)`. A `null` child shows nothing.
- **Threads**: states change on the thread of the interface. After an `await` in an action, the code is already back there;
  elsewhere, `App.RunOnMainThread`.
- **Errors**: `VekaException`. `App.OnException` receives what an action or a view throws; without it, the app stops.

## In this repository

There is no package yet. With Rust and .NET 10:

```
cargo build -p veka-ffi
dotnet run --project bindings/csharp/Counter
dotnet test bindings/csharp/Veka.Tests
```

`Veka/Generated` comes from `veka.h` and from the schema of the views and modifiers, the one of `.vk` and of the editor:
`cargo xtask header` writes it again, and the CI checks it. The rest of `Veka/` is written by hand.

## Not there yet

Long lists and tables built on demand, `Canvas`, drag and drop, file dialogs, menu bars, storage, `.vk` views, and a
NuGet package.
