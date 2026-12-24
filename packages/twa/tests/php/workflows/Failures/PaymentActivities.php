<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface]
interface PaymentActivities
{
    #[ActivityMethod]
    public function pay(int $amount): string;
}
