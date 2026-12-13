<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Activity;

use Spiral\Attributes\AnnotationReader;
use Spiral\Attributes\AttributeReader;
use Spiral\Attributes\Composite\SelectiveReader;
use Temporal\Internal\Declaration\Reader\ActivityReader;
use Temporal\Tests\Unit\AbstractUnit;

final class ActivityPrototypeTestCase extends AbstractUnit
{
    private ActivityReader $activityReader;

    #[\Testo\Test]
    public function testNoMagicMethods(): void
    {
        $protos = $this->activityReader->fromClass(MagicActivity::class);

        \Testo\Assert::count($protos, 1);
        \Testo\Assert::same($protos[0]->getID(), 'MagicActivity.Do');
    }

    #[\Testo\Test]
    public function testInstanceLeaks(): void
    {
        $instance = new DummyActivity();
        $proto = $this->activityReader
            ->fromClass(DummyActivity::class)[0];

        $refProto = \WeakReference::create($proto);
        $refInstance = \WeakReference::create($proto->getInstance());
        $refHandler = \WeakReference::create($proto->getHandler());
        $refInstanceHandler = \WeakReference::create($proto->getInstance()->getHandler());
        $refActivity = \WeakReference::create($proto->getInstance()->getContext());

        unset($proto, $instance);

        \Testo\Assert::null($refInstanceHandler->get());
        \Testo\Assert::null($refActivity->get());
        \Testo\Assert::null($refProto->get());
        \Testo\Assert::null($refHandler->get());
        \Testo\Assert::null($refInstance->get());
    }

    #[\Testo\Test]
    public function testProtoWithInstanceImmutabilityAndLeaks(): void
    {
        $instance = new DummyActivity();
        $proto = $this->activityReader
            ->fromClass(DummyActivity::class)[0];
        $newProto = $proto->withInstance($instance);
        // References
        $refProto = \WeakReference::create($proto);
        $refNewProto = \WeakReference::create($newProto);

        // New object is result of clone operation
        \Testo\Assert::notSame($newProto, $proto);

        // There is no leaks after scope destroying
        unset($proto, $newProto);
        \Testo\Assert::null($refProto->get());
        \Testo\Assert::null($refNewProto->get());
    }

    #[\Testo\Test]
    public function testGetInstanceFromObject(): void
    {
        $instance = new DummyActivity();
        $proto = $this->activityReader->fromClass(DummyActivity::class)[0];
        $proto = $proto->withInstance($instance);

        \Testo\Assert::same($proto->getInstance()->getContext(), $instance);
    }

    #[\Testo\Test]
    public function testGetInstanceFromClass(): void
    {
        $proto = $this->activityReader->fromClass(DummyActivity::class)[0];

        \Testo\Assert::instanceOf($proto->getInstance()->getContext(), DummyActivity::class);
    }

    #[\Testo\Test]
    public function testGetInstanceFromFactory(): void
    {
        $proto = $this->activityReader->fromClass(DummyActivity::class)[0];
        $protoWithFactory = $proto->withFactory(static fn() => new DummyActivity());

        \Testo\Assert::instanceOf($protoWithFactory->getInstance()->getContext(), DummyActivity::class);
    }

    #[\Testo\Test]
    public function testLocalActivityFlag(): void
    {
        $proto = $this->activityReader->fromClass(DummyActivity::class)[0];
        \Testo\Assert::false($proto->isLocalActivity());

        $proto = $this->activityReader->fromClass(DummyLocalActivity::class)[0];
        \Testo\Assert::true($proto->isLocalActivity());
    }

    #[\Testo\Test]
    public function testFactoryCreatesNewInstances(): void
    {
        $proto = $this->activityReader->fromClass(DummyActivity::class)[0];
        $protoWithFactory = $proto->withFactory(static fn() => new DummyActivity());

        \Testo\Assert::equals($protoWithFactory->getInstance()->getContext(), $protoWithFactory->getInstance()->getContext());
        \Testo\Assert::notSame($protoWithFactory->getInstance()->getContext(), $protoWithFactory->getInstance()->getContext());
    }

    #[\Testo\Test]
    public function testFactoryAcceptsReflectionClassOfActivity(): void
    {
        $proto = $this->activityReader->fromClass(DummyActivity::class)[0];
        $protoWithFactory = $proto->withFactory(static fn(\ReflectionClass $reflectionClass) => $reflectionClass->newInstance());

        \Testo\Assert::equals($protoWithFactory->getInstance()->getContext(), $protoWithFactory->getInstance()->getContext());
        \Testo\Assert::notSame($protoWithFactory->getInstance()->getContext(), $protoWithFactory->getInstance()->getContext());
    }

    #[\Testo\Test]
    public function testGetFactory(): void
    {
        $proto = $this->activityReader->fromClass(DummyActivity::class)[0];
        $protoWithFactory = $proto->withFactory(static fn(\ReflectionClass $reflectionClass) => $reflectionClass->newInstance());

        \Testo\Assert::null($proto->getFactory());
        \Testo\Assert::notNull($protoWithFactory->getFactory());
    }

    #[\Testo\Lifecycle\BeforeTest]
    protected function setUp(): void
    {
        $this->activityReader = new ActivityReader(new SelectiveReader([new AnnotationReader(), new AttributeReader()]));
    }
}
