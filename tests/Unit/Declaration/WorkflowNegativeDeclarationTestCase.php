<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Unit\Declaration;

use Temporal\Exception\InstantiationException;
use Temporal\Internal\Declaration\Instantiator\WorkflowInstantiator;
use Temporal\Internal\Declaration\Reader\WorkflowReader;
use Temporal\Tests\Fixtures\PipelineProvider;
use Temporal\Tests\Unit\Declaration\Fixture\UnannotatedClass;
use Temporal\Tests\Unit\Declaration\Fixture\WorkflowWithMultipleMethods;
use Temporal\Tests\Unit\Declaration\Fixture\WorkflowWithoutHandler;
use Temporal\Workflow\WorkflowInterface;

#[\Testo\Filter\Group('unit', 'declaration')]
class WorkflowNegativeDeclarationTestCase extends AbstractDeclaration
{
    /**
     * @param WorkflowReader $reader
     * @throws \ReflectionException
     */
    #[\Testo\Data\DataProvider('workflowReaderDataProvider')]
    #[\Testo\Test]
    public function testWorkflowWithoutInterfaceAttribute(WorkflowReader $reader): void
    {
        \Testo\Expect::exception(\LogicException::class)->withMessageContaining(\vsprintf(
            'Workflow class %s or one of his parents (i.e. class, interface or trait) must contain #[%s] attribute',
            [
                UnannotatedClass::class,
                WorkflowInterface::class,
            ]
        ));

        $reader->fromClass(UnannotatedClass::class);
    }

    /**
     * @param WorkflowReader $reader
     * @throws \ReflectionException
     */
    #[\Testo\Data\DataProvider('workflowReaderDataProvider')]
    #[\Testo\Test]
    public function testWorkflowMethodDuplication(WorkflowReader $reader): void
    {
        \Testo\Expect::exception(\LogicException::class);

        $reader->fromClass(WorkflowWithMultipleMethods::class);
    }

    /**
     * @param WorkflowReader $reader
     * @throws \ReflectionException
     */
    #[\Testo\Data\DataProvider('workflowReaderDataProvider')]
    #[\Testo\Test]
    public function testWorkflowWithoutHandlerInstantiation(WorkflowReader $reader): void
    {
        \Testo\Expect::exception(InstantiationException::class)->withMessageContaining(\sprintf('Unable to instantiate workflow "%s" without handler method', WorkflowWithoutHandler::class));

        $protorype = $reader->fromClass(WorkflowWithoutHandler::class);

        (new WorkflowInstantiator())->instantiate($protorype);
    }
}
