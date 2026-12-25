<?php

declare(strict_types=1);

namespace App\Lint;

final class Wallet
{
    public int $cents = 100;

    public function has(int $cents): bool
    {
        return $this->cents >= $cents;
    }
}
