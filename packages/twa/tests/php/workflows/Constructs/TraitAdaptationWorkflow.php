<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TraitAdaptationWorkflow
{
    use Tools, OtherTools {
        OtherTools::name insteadof Tools;
        Tools::name as private toolsName;
        shared as public;
    }

    #[WorkflowMethod('TraitAdaptation')]
    public function run()
    {
        yield Workflow::timer(1);

        return [$this->name(), $this->toolsName(), $this->shared()];
    }
}
