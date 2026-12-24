<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AnonymousErrorWorkflow
{
    #[WorkflowMethod('AnonymousError')]
    public function run()
    {
        yield Workflow::timer(1);

        throw new class extends \Error {
            public function __construct()
            {
                parent::__construct('The task fails');
            }
        };
    }
}
