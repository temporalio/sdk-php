<?php

declare(strict_types=1);

namespace App\Attack;

final class Dice
{
    public function roll(): int
    {
        return mt_rand(1, 6);
    }
}
