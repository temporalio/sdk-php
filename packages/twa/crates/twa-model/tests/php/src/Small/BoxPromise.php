<?php

declare(strict_types=1);

namespace Example\Small;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class BoxPromise
{
    #[WorkflowMethod]
    public function run()
    {
        $old = new Box(1);
        $promise = Workflow::async(static function () {
            yield Workflow::timer(1);

            return new Box(2);
        });
        yield Workflow::timer($old->size);
        yield Workflow::timer(1);
        $box = yield $promise;

        return $box->size;
    }
}
