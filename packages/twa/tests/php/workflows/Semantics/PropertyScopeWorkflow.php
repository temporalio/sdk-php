<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PropertyScopeWorkflow extends PropertyScopeBase
{
    public const VALUE = 2;

    #[WorkflowMethod('PropertyScope')]
    public function run()
    {
        return $this->value;
    }
}
