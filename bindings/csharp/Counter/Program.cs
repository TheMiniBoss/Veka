// A window with text, shapes, stacks and a button that counts the clicks: the view of
// crates/veka/examples/counter.rs, in C#.
//
//     cargo build -p veka-ffi
//     dotnet run --project bindings/csharp/Counter

using Veka;
using static Veka.UI;

App.Run<CounterView>("Counter", 480, 320);

class CounterView : View
{
    readonly State<int> clicks = new(0);

    protected override Element Body() =>
        VStack(spacing: 16,
            Text("Hello Veka").Font(Font.Title),
            HStack(spacing: 12,
                RoundedRectangle(12).Fill(Paint.Accent).Frame(80, 48),
                Capsule().Fill(Paint.Orange).Frame(96, 48),
                Circle().Fill(Paint.Green).Frame(48, 48)),
            Button($"Clicks: {clicks.Value}", () => clicks.Value++))
        .Padding(24);
}
