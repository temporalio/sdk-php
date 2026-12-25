<?php
function outside(...$given)
{
    static $state = SEED;
    static $kept = [];
    $next = function (int $count) use (&$state) {
        $state = ($state * 1103515245 + 12345) % 2147483648;

        return ($state >> 16) % $count;
    };
    foreach ($given as $value) {
        outside_change($value, $next, 2);
        $kept[] = $value;
    }
    if ($next(8) == 0) {
        throw match ($next(3)) {
            0 => new Exception('outside'),
            1 => new Error('outside'),
            2 => new TypeError('outside'),
        };
    }
    if ($next(4) == 0 && $kept) {
        return $kept[$next(count($kept))];
    }

    return outside_value($next, 2);
}

function outside_value($next, $depth)
{
    $kind = $next($depth > 0 ? 12 : 9);
    if ($kind == 9) {
        return match ($next(5)) {
            0 => [],
            1 => [outside_value($next, $depth - 1)],
            2 => ['a' => outside_value($next, $depth - 1), 'b' => outside_value($next, $depth - 1)],
            3 => [outside_value($next, $depth - 1), 'a' => 1, 5 => 'z'],
            4 => [[1, 2], ['a' => [3]]],
        };
    }
    if ($kind == 10) {
        $object = new stdClass;
        $object->a = outside_value($next, $depth - 1);
        if ($next(2)) {
            $object->b = outside_value($next, $depth - 1);
        }

        return $object;
    }
    if ($kind == 11) {
        $value = outside_value($next, $depth - 1);

        return function ($x = null, $y = null) use ($value) {
            return $x ?? $value;
        };
    }

    return [null, false, true, 0, $next(9) - 3, 1.5, 'a', '7', ''][$kind];
}

function outside_change($value, $next, $depth)
{
    if ($depth == 0) {
        return;
    }
    if (is_array($value)) {
        foreach ($value as $item) {
            outside_change($item, $next, $depth - 1);
        }

        return;
    }
    if ($value instanceof Closure) {
        if ($next(2)) {
            try {
                $value(outside_value($next, 1), outside_value($next, 1));
            } catch (Throwable $error) {
            }
        }

        return;
    }
    if ($value instanceof Generator || !($value instanceof stdClass || $value instanceof C0)) {
        return;
    }
    foreach (['a', 'b', 'c'] as $name) {
        if ($next(3) == 0) {
            $value->$name = outside_value($next, 1);
        }
    }
    if ($value instanceof stdClass) {
        return;
    }
    if ($next(2)) {
        try {
            $value->m0(outside_value($next, 1), outside_value($next, 1));
        } catch (Throwable $error) {
        }
    }
}
