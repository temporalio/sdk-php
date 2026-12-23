<?php

declare(strict_types=1);

namespace Example\Late;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface]
interface Steps
{
    #[ActivityMethod]
    public function flag(): bool;

    #[ActivityMethod]
    public function charge(int $amount): void;
}
