<?php

declare(strict_types=1);

namespace App\OperationNames;

final class Undo
{
    private array $names = [];

    public function add(string $name): void
    {
        $this->names[] = $name;
    }

    public function names(): array
    {
        return $this->names;
    }
}
