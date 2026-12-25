<?php

declare(strict_types=1);

namespace App\Constructs;

trait Tools
{
    private function name(): string
    {
        return 'tools';
    }

    private function shared(): string
    {
        return 'shared ' . $this->name();
    }
}
