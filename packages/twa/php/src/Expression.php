<?php

declare(strict_types=1);

namespace Temporal\Twa;

final class Expression
{
    public static function of(mixed $value): self
    {
        return new self();
    }

    public function equals(mixed $other): self
    {
        return $this;
    }

    public function lessThan(mixed $other): self
    {
        return $this;
    }

    public function greaterThan(mixed $other): self
    {
        return $this;
    }

    public function oneOf(mixed ...$values): self
    {
        return $this;
    }

    public function logicalNot(): self
    {
        return $this;
    }

    public function logicalAnd(self ...$others): self
    {
        return $this;
    }

    public function logicalOr(self ...$others): self
    {
        return $this;
    }

    public function implies(self $other): self
    {
        return $this;
    }
}
