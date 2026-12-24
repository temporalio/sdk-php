<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Activity\ActivityInterface;
use Temporal\Common\MethodRetry;

#[ActivityInterface]
interface RetriedPayments
{
    #[MethodRetry(maximumAttempts: 1)]
    public function pay(int $amount): string;
}
