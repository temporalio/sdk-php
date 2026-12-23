<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnusedLocal
{
    #[WorkflowMethod]
    public function run()
    {
        $f = fn () => time();
        return 1;
    }
}
