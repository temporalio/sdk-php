<?php

declare(strict_types=1);

namespace App\Game;

use Temporal\Activity\ActivityInterface;

#[ActivityInterface]
interface StockActivity
{
    public function first();

    public function second();

    public function count(int $items): void;

    public function drop(): void;
}
