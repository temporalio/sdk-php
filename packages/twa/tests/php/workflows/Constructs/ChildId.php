<?php

declare(strict_types=1);

namespace App\Constructs;

final readonly class ChildId
{
    private function __construct(public string $id) {}

    public static function of(string $name): self
    {
        return new self('child-of-' . $name);
    }

    public function toString(): string
    {
        return $this->id;
    }
}
