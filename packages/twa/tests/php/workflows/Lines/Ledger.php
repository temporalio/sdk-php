<?php

declare(strict_types=1);

namespace App\Lines;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface]
interface Ledger
{
    #[ActivityMethod('load')]
    public function load(): Receipt;

    #[ActivityMethod('refund')]
    public function refund(): Refund;

    #[ActivityMethod('cost')]
    public function cost(): int;
}
