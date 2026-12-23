<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MixedTypeTestWorkflow
{
    #[WorkflowMethod]
    public function run(bool $flag)
    {
        return is_int($flag ? 1 : 'a');
    }
}
