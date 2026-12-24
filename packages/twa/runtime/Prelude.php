<?php

declare(strict_types=1);

namespace Twa;

final class Prelude
{
    public static function each(array $items)
    {
        foreach ($items as $item) {
            yield $item;
        }
    }

    public static function array_map(callable $callback, array $items): array
    {
        $result = [];
        foreach ($items as $key => $item) {
            $result[$key] = $callback($item);
        }

        return $result;
    }

    public static function array_filter(array $items, callable $callback): array
    {
        $result = [];
        foreach ($items as $key => $item) {
            if ($callback($item)) {
                $result[$key] = $item;
            }
        }

        return $result;
    }

    public static function array_filter_true(array $items): array
    {
        $result = [];
        foreach ($items as $key => $item) {
            if ($item) {
                $result[$key] = $item;
            }
        }

        return $result;
    }

    public static function array_filter_by_key(array $items, callable $callback): array
    {
        $result = [];
        foreach ($items as $key => $item) {
            if ($callback($key)) {
                $result[$key] = $item;
            }
        }

        return $result;
    }

    public static function array_filter_by_both(array $items, callable $callback): array
    {
        $result = [];
        foreach ($items as $key => $item) {
            if ($callback($item, $key)) {
                $result[$key] = $item;
            }
        }

        return $result;
    }

    public static function array_reduce(array $items, callable $callback, $initial = null)
    {
        $result = $initial;
        foreach ($items as $item) {
            $result = $callback($result, $item);
        }

        return $result;
    }

    public static function array_chunk(array $items, int $length): array
    {
        if ($length < 1) {
            throw new \ValueError('array_chunk(): Argument #2 ($length) must be greater than 0');
        }
        $result = [];
        $chunk = [];
        foreach ($items as $item) {
            $chunk[] = $item;
            if (count($chunk) === $length) {
                $result[] = $chunk;
                $chunk = [];
            }
        }
        if ($chunk !== []) {
            $result[] = $chunk;
        }

        return $result;
    }

    public static function end(array $items)
    {
        $result = false;
        foreach ($items as $item) {
            $result = $item;
        }

        return $result;
    }

    public static function array_walk(array $items, callable $callback): void
    {
        foreach ($items as $key => $item) {
            $callback($item, $key);
        }
    }

    public static function reset(array $items)
    {
        foreach ($items as $item) {
            return $item;
        }

        return false;
    }

    public static function usort(array $items, callable $callback): array
    {
        $result = [];
        foreach ($items as $item) {
            $next = [];
            $isPlaced = false;
            foreach ($result as $other) {
                if (!$isPlaced && $callback($item, $other) < 0) {
                    $next[] = $item;
                    $isPlaced = true;
                }
                $next[] = $other;
            }
            if (!$isPlaced) {
                $next[] = $item;
            }
            $result = $next;
        }

        return $result;
    }

    public static function uasort(array $items, callable $callback): array
    {
        $result = [];
        foreach ($items as $key => $item) {
            $next = [];
            $isPlaced = false;
            foreach ($result as $position => $other) {
                if (!$isPlaced && $callback($item, $other) < 0) {
                    $next[$key] = $item;
                    $isPlaced = true;
                }
                $next[$position] = $other;
            }
            if (!$isPlaced) {
                $next[$key] = $item;
            }
            $result = $next;
        }

        return $result;
    }

    public static function sort(array $items): array
    {
        return self::usort($items, static fn(int $item, int $other): int => $item <=> $other);
    }

    public static function rsort(array $items): array
    {
        return self::usort($items, static fn(int $item, int $other): int => $other <=> $item);
    }

    public static function asort(array $items): array
    {
        return self::uasort($items, static fn(int $item, int $other): int => $item <=> $other);
    }

    public static function arsort(array $items): array
    {
        return self::uasort($items, static fn(int $item, int $other): int => $other <=> $item);
    }

    public static function array_splice(array $items, int $offset, ?int $length = null, array $replacement = []): array
    {
        $size = count($items);
        $start = $offset < 0 ? max(0, $size + $offset) : min($size, $offset);
        $end = $size;
        if ($length !== null) {
            $end = $length < 0 ? max($start, $size + $length) : min($size, $start + $length);
        }

        return array_merge(array_slice($items, 0, $start), array_values($replacement), array_slice($items, $end));
    }
}
