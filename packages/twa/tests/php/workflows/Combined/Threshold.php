<?php

declare(strict_types=1);

namespace App\Combined;

final class Threshold
{
    public function isOver($price, int $limit): bool
    {
        if ($price > $limit) {
            return true;
        }

        return false;
    }
}
