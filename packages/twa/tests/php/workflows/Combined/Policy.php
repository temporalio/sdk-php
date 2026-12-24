<?php

declare(strict_types=1);

namespace App\Combined;

final class Policy
{
    public function isRefunded($price, int $limit): bool
    {
        return (new Threshold())->isOver($price, $limit);
    }
}
