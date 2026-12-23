<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MethodScopeWorkflow extends MethodScopeBase
{
    #[WorkflowMethod('MethodScope')]
    public function run()
    {
        return $this->first();
    }

    public static function number()
    {
        return 2;
    }
}
