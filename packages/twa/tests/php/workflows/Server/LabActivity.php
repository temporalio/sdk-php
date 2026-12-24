<?php

declare(strict_types=1);

namespace App\Server;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface(prefix: 'Lab.')]
interface LabActivity
{
    #[ActivityMethod]
    public function work(int $milliseconds, string $effect): string;
}
