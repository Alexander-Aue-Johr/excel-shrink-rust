using System;
using System.IO;

/// <summary>Reject incomplete native exports before acknowledging their capture.</summary>
public static class CapturePng
{
    private static readonly uint[] CrcTable = BuildCrcTable();
    private static readonly byte[] Signature = { 137, 80, 78, 71, 13, 10, 26, 10 };

    public static bool IsCompleteFile(string path)
    {
        try
        {
            // Do not validate a file while Excel is still writing it.
            using (var stream = File.Open(path, FileMode.Open, FileAccess.Read, FileShare.None))
                return HasCompleteChunks(stream);
        }
        catch (IOException) { return false; }
    }

    // This checks the container, not decoded pixel equality. The comparison
    // decoder remains responsible for validating the compressed image stream.
    private static bool HasCompleteChunks(Stream stream)
    {
        if (stream.Length < 45) return false;
        var buffer = new byte[65536];
        using (var reader = new BinaryReader(stream))
        {
            foreach (var expected in Signature)
                if (reader.ReadByte() != expected) return false;
            var first = true;
            var imageDataSeen = false;
            while (stream.Position + 12 <= stream.Length)
            {
                var length = ReadBigEndian(reader);
                if (length > stream.Length - stream.Position - 8) return false;
                var kind = reader.ReadBytes(4);
                var header = IsKind(kind, "IHDR");
                if (first ? !header || length != 13 : header) return false;
                var crc = UpdateCrc(0xffffffff, kind, kind.Length);
                long remaining = length;
                if (first)
                {
                    var dimensions = reader.ReadBytes(13);
                    if (dimensions.Length != 13 || ReadBigEndian(dimensions, 0) == 0 ||
                        ReadBigEndian(dimensions, 4) == 0) return false;
                    crc = UpdateCrc(crc, dimensions, dimensions.Length);
                    remaining = 0;
                }
                while (remaining > 0)
                {
                    var count = stream.Read(buffer, 0, (int)Math.Min(remaining, buffer.Length));
                    if (count == 0) return false;
                    crc = UpdateCrc(crc, buffer, count);
                    remaining -= count;
                }
                if ((crc ^ 0xffffffff) != ReadBigEndian(reader)) return false;
                if (IsKind(kind, "IDAT")) imageDataSeen = true;
                if (IsKind(kind, "IEND"))
                    return length == 0 && imageDataSeen && stream.Position == stream.Length;
                first = false;
            }
        }
        return false;
    }

    private static bool IsKind(byte[] bytes, string kind)
    {
        for (var index = 0; index < 4; index++)
            if (bytes[index] != kind[index]) return false;
        return true;
    }

    private static uint ReadBigEndian(BinaryReader reader)
    {
        return ((uint)reader.ReadByte() << 24) | ((uint)reader.ReadByte() << 16) |
               ((uint)reader.ReadByte() << 8) | reader.ReadByte();
    }

    private static uint ReadBigEndian(byte[] bytes, int offset)
    {
        return ((uint)bytes[offset] << 24) | ((uint)bytes[offset + 1] << 16) |
               ((uint)bytes[offset + 2] << 8) | bytes[offset + 3];
    }

    private static uint UpdateCrc(uint crc, byte[] bytes, int count)
    {
        for (var index = 0; index < count; index++)
            crc = CrcTable[(int)((crc ^ bytes[index]) & 255)] ^ (crc >> 8);
        return crc;
    }

    private static uint[] BuildCrcTable()
    {
        var table = new uint[256];
        for (var index = 0; index < table.Length; index++)
        {
            var crc = (uint)index;
            for (var bit = 0; bit < 8; bit++)
                crc = (crc & 1) != 0 ? 0xedb88320 ^ (crc >> 1) : crc >> 1;
            table[index] = crc;
        }
        return table;
    }
}
