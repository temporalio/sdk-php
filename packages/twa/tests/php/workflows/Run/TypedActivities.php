<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;
use Temporal\DataConverter\Bytes;

#[ActivityInterface]
interface TypedActivities
{
    #[ActivityMethod('receipt')]
    public function receipt(): Receipt;

    #[ActivityMethod('archive')]
    public function archive(): Bytes;
}
