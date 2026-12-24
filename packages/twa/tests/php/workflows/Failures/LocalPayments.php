<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Activity\ActivityMethod;
use Temporal\Activity\LocalActivityInterface;

#[LocalActivityInterface]
interface LocalPayments
{
    #[ActivityMethod]
    public function pay(int $amount): string;
}
