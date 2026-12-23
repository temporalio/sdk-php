<?php

declare(strict_types=1);

namespace Temporal\Twa;

final class Activity
{
    public static function of(string $name): self
    {
        return new self();
    }

    public function with(mixed ...$arguments): self
    {
        return $this;
    }

    public function started(): Expression
    {
        return new Expression();
    }

    public function completed(): Expression
    {
        return new Expression();
    }

    public function failed(): Expression
    {
        return new Expression();
    }

    public function cancelled(): Expression
    {
        return new Expression();
    }

    public function executed(): Expression
    {
        return new Expression();
    }

    public function calls(): Expression
    {
        return new Expression();
    }

    public function calledWith(mixed ...$arguments): Expression
    {
        return new Expression();
    }

    public function open(): Expression
    {
        return new Expression();
    }
}
