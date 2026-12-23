<?php

declare(strict_types=1);

namespace Temporal\Twa;

final class Run
{
    public static function status(string $status): Expression
    {
        return new Expression();
    }

    public static function finished(): Expression
    {
        return new Expression();
    }

    public static function result(string ...$path): Expression
    {
        return new Expression();
    }

    public static function property(string ...$path): Expression
    {
        return new Expression();
    }

    public static function continuation(string ...$path): Expression
    {
        return new Expression();
    }

    public static function query(string $name, mixed ...$arguments): Expression
    {
        return new Expression();
    }
}
