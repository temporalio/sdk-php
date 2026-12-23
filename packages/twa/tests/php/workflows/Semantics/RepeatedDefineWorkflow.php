<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

\define('REPEATED_SCALE', 1);
\define('REPEATED_SCALE', 2);

#[WorkflowInterface]
final class RepeatedDefineWorkflow
{
    #[WorkflowMethod('RepeatedDefine')]
    public function run()
    {
        return REPEATED_SCALE;
    }
}
