using System;
using System.Collections.Generic;
using System.Linq;
using System.Text.Json;
using System.IO;

namespace Praline;

public sealed class Companion
{
    public double Food { get; set; } = .55;
    public double Water { get; set; } = .64;
    public double Energy { get; set; } = .94;
    public double Trust { get; set; } = .30;
    public double Stress { get; set; }
    public double Wait { get; set; }
    public DateTime Time { get; set; } = DateTime.UtcNow;
    public Dictionary<string, double> Weights { get; set; } = new();
    public double[] Hidden { get; set; } = new double[3];
    public double[] Readout { get; set; } = new double[3];
    public int Count { get; set; }
    public int Hits { get; set; }
    public int Attempts { get; set; }
    public string Last { get; set; } = "";
    public int Gain { get; set; }
    public void Age(double dt, bool rest = false)
    {
        dt = Math.Clamp(dt, 0, 28800);
        Food = Math.Max(0, Food - dt / 21600);
        Water = Math.Max(0, Water - dt / 14400);
        Energy = Math.Clamp(Energy + dt * (rest ? .014 : -.004), 0, 1);
        Wait = Math.Max(0, Wait - dt);
        Stress = Math.Max(0, Stress - dt * .063);
    }
    double[] Context(double need)
    {
        double[] x = [Energy - .5, Math.Min(1, Stress), need];
        return x.Select((v, i) => Math.Tanh(.82 * v + .35 * Hidden[i] - .12 * Hidden[(i + 1) % 3])).ToArray();
    }
    public double Predict(string cue, double need = 0) =>
        Math.Tanh(Weights.GetValueOrDefault(cue) + Context(need).Zip(Readout, (a, b) => a * b).Sum());
    public void Learn(string cue, double reward, double need = 0)
    {
        var before = Weights.GetValueOrDefault(cue);
        double value = Predict(cue, need);
        double error = (reward - value) * (1 - value * value);
        Weights[cue] = Math.Clamp(before + .33 * error, -1.35, 1.35);
        Hidden = Context(need);
        for (int i = 0; i < 3; i++) Readout[i] = Math.Clamp(Readout[i] + .035 * error * Hidden[i], -.15, .15);
        Gain = (int)Math.Round(100 * (Math.Tanh(Weights[cue]) - Math.Tanh(before)));
        Last = cue;
        Count++;
    }
    public string Summary()
    {
        var cue = Weights.OrderByDescending(w => Math.Abs(w.Value)).FirstOrDefault();
        return Count == 0 ? "Il apprend à te connaître." :
            $"{Count} expériences   ·   {Hits}/{Attempts} cibles touchées\n{(cue.Value >= 0 ? "Il aime" : "Il évite")} {cue.Key}\n{Last}   {Gain:+0;-0;0} pts d’affinité";
    }
    public static Companion Load(string path)
    {
        if (File.Exists(path))
        {
            try
            {
                var value = JsonSerializer.Deserialize<Companion>(File.ReadAllText(path));
                if (value != null)
                {
                    value.Age((DateTime.UtcNow - value.Time).TotalSeconds, true);
                    return value;
                }
            }
            catch (Exception e) when (e is IOException or JsonException or UnauthorizedAccessException) { }
        }
        return new Companion();
    }
    public void Save(string path)
    {
        Time = DateTime.UtcNow;
        Directory.CreateDirectory(Path.GetDirectoryName(path)!);
        File.WriteAllText(path + ".tmp", JsonSerializer.Serialize(this));
        File.Move(path + ".tmp", path, true);
    }
}
