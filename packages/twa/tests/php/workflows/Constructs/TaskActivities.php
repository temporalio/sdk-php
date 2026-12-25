<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface]
interface TaskActivities
{
    #[ActivityMethod('analyze')]
    public function analyze(Task $task): string;

    #[ActivityMethod('finish')]
    public function finish(Task $task, string $result): void;
}
