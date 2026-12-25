<?php

declare(strict_types=1);

namespace App\Callables;

use App\Real\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnpackedCallableWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $names = yield Shop::activities()->names();

        return (new Doubler(...$names))->apply(1);
    }
}
