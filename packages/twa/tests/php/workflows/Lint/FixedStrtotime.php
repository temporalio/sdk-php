<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FixedStrtotime
{
    #[WorkflowMethod]
    public function run()
    {
        strtotime('2020-01-01 00:00:00 UTC');
        strtotime(datetime: '@0');
        strtotime('+1 day', 0);
    }
}
