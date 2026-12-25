<?php

declare(strict_types=1);

namespace Example\Small;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Boxes
{
    #[WorkflowMethod]
    public function run()
    {
        $box = new Box(1);
        while (true) {
            $box = new Box($box->size === 1 ? 2 : 1);
            yield Workflow::timer($box->size);
        }
    }
}
