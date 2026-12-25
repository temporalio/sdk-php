<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ConstantMatch
{
    #[WorkflowMethod]
    public function run()
    {
        return match (2) { 1 => time(), default => 0 };
    }
}
