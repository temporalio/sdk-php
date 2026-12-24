<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ObjectConversionWorkflow
{
    #[WorkflowMethod('ObjectConversion')]
    public function run(string $name)
    {
                $person = (object) ['name' => $name];
                yield Workflow::timer(1);

                return $person->name;
    }
}
