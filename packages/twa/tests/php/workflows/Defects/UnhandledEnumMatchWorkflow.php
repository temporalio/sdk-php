<?php

declare(strict_types=1);

namespace App\Defects;

use App\Semantics\Size;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnhandledEnumMatchWorkflow
{
    #[WorkflowMethod]
    public function run(Size $size)
    {
        yield Workflow::timer(1);
        try {
            return match ($size) {
                Size::Small => 'small',
            };
        } catch (\UnhandledMatchError $error) {
            return $error->getMessage();
        }
    }
}
