<?php

declare(strict_types=1);

namespace App\Unsupported;

abstract class PrivateShadowBase
{
    private int $value = 1;

    public function base(): int
    {
        return $this->value;
    }
}
