<?php

declare(strict_types=1);

namespace App\Server;

use Temporal\Activity\ActivityMethod;
use Temporal\Activity\LocalActivityInterface;

#[LocalActivityInterface(prefix: 'LabLocal.')]
interface LabLocalActivity
{
    #[ActivityMethod]
    public function fail(): string;
}
