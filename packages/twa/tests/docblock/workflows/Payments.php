<?php

declare(strict_types=1);

namespace Shop;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface]
interface Payments
{
    #[ActivityMethod('pay')]
    public function pay(int $amount): string;
}
