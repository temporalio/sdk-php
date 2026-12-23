<?php

declare(strict_types=1);

namespace Temporal\Twa;

final class Update
{
    public static function of(string $name): self
    {
        return new self();
    }

    public function with(mixed ...$arguments): self
    {
        return $this;
    }

    public function accepted(): Expression
    {
        return new Expression();
    }

    public function rejected(): Expression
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

    public function completedWith(mixed $result): Expression
    {
        return new Expression();
    }
}
