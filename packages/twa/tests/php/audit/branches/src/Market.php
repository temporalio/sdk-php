<?php

declare(strict_types=1);

namespace Example\Branches;

use Temporal\Activity\ActivityInterface;

#[ActivityInterface]
interface Market
{
    public function price(): float;

    public function sell(): void;
}
